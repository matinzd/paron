#!/bin/bash
# Build one app of the folder real-apps on Linux, in a virtual machine on a Mac of GitHub. So the SDK of
# Apple stays on the Mac that has it.
#
#   scripts/build-real-app-in-linux.sh <name> <folder for the logs and the app> <folder with Linux>
#
# scripts/build-real-app-image.sh makes that folder. These Macs cannot start a virtual machine with the
# help of the processor, so qemu imitates one, and a build takes about 40 times as long as on the same Mac
# without Linux. It needs qemu, and `paron` on the PATH.
set -eu

name=$1
# shellcheck source=real-apps/steps.sh
. "$(dirname "$0")/../real-apps/steps.sh"
on_a_mac_of_github "$name"
mkdir -p "$2"
out=$(cd "$2" && pwd)
linux=$(cd "$3" && pwd)
cd "$(dirname "$0")/.."

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/in/paron"
(cd "$work/in" && paron sdk pack && mv ./*.tar.gz sdk.tar.gz)
cp -R real-apps scripts "$work/in/paron"
date +%s >"$work/in/date"
printf '%s\n' "$name" >"$work/in/name"
# The quotes at END keep it a fixed text: nothing of this shell gets into the commands of Linux.
cat >"$work/in/run" <<'END'
date -s "@$(cat /in/date)"
mount -t proc proc /proc
mount -t sysfs sys /sys
mount -t tmpfs tmp /run
mkdir -p /dev/pts /dev/shm && mount -t devpts pts /dev/pts && mount -t tmpfs shm /dev/shm
ln -s /proc/self/fd /dev/fd && ln -s /proc/self/fd/0 /dev/stdin
ln -s /proc/self/fd/1 /dev/stdout && ln -s /proc/self/fd/2 /dev/stderr
ip link set lo up && ip link set eth0 up
ip addr add 10.0.2.15/24 dev eth0 && ip route add default via 10.0.2.2
rm -f /etc/resolv.conf && echo nameserver 10.0.2.3 >/etc/resolv.conf
. /environment
export HOME=/root
cd /in
paron sdk install sdk.tar.gz
mkdir /out
name=$(cat name)
start=$(date +%s)
# An app that hangs leaves its logs too.
error=$(timeout -v -k 60 3h paron/scripts/build-real-app.sh "$name" /out </dev/null 2>&1) && result=builds || result=stops
printf '%s\t%s\t%s\t%s\n' "$name" "$result" $(($(date +%s) - start)) \
    "$(echo "$error" | tail -n 1 | tr '\t' ' ' | cut -c1-300)" >/out/result.tsv
tar -cf /dev/vdc -C /out .
sync
echo o >/proc/sysrq-trigger
sleep 60
END
# Without a file system: Linux reads and writes a tar on these disks.
COPYFILE_DISABLE=1 tar -cf "$work/in.tar" -C "$work" in
mkfile -n 8g "$work/out.tar"
# The changes of the disk, such as the SDK on it, are gone when qemu stops.
qemu-system-aarch64 -M virt -cpu max,pauth-impdef=on -accel tcg,thread=multi -smp 3 -m 5120 \
    -kernel "$linux/kernel" -no-reboot -nographic -nic user,model=virtio-net-pci \
    -append 'root=/dev/vda rw console=ttyAMA0 net.ifnames=0 panic=-1 init=/bin/sh -- -c "tar -xmf /dev/vdb -C / && . /in/run"' \
    -drive "file=$linux/disk,if=none,id=a,format=raw,snapshot=on" -device virtio-blk-pci,drive=a,addr=5 \
    -drive "file=$work/in.tar,if=none,id=b,format=raw,readonly=on" -device virtio-blk-pci,drive=b,addr=6 \
    -drive "file=$work/out.tar,if=none,id=c,format=raw" -device virtio-blk-pci,drive=c,addr=7 \
    </dev/null >"$out/linux.log" 2>&1 || true
tar -xf "$work/out.tar" -C "$out"
cat "$out/result.tsv"
