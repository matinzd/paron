//! The scripts of the repository that people start by hand.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn git(folder: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(arguments)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn the_container_gets_the_files_that_git_would_take() {
    let out = std::env::temp_dir().join(format!("paron_in_docker_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let tree = out.join("tree");
    fs::create_dir_all(tree.join("target")).unwrap();
    git(&out, &["init", "-q", "tree"]);
    fs::write(tree.join(".gitignore"), "/target/\n").unwrap();
    for name in ["same", "changed", "deleted"] {
        fs::write(tree.join(name), "old").unwrap();
    }
    git(&tree, &["add", "."]);
    git(&tree, &["commit", "-qm", "a"]);
    // One that git ignores, but that the user wants in the next commit.
    fs::write(tree.join("target/wanted"), "new").unwrap();
    git(&tree, &["add", "-f", "target/wanted"]);
    fs::write(tree.join("changed"), "new").unwrap();
    fs::remove_file(tree.join("deleted")).unwrap();
    fs::write(tree.join("added"), "new").unwrap();
    fs::write(tree.join("target/program"), "for another system").unwrap();
    let state = || {
        (
            git(&tree, &["status", "--short"]),
            git(&tree, &["count-objects"]),
        )
    };
    let before = state();

    // A `docker` that only keeps the archive it gets, and says where it goes to.
    let docker = out.join("docker");
    let text = format!(
        "#!/bin/sh\nif [ \"$1\" = cp ]; then cat >'{0}/ws.tar'; echo \"$@\" >'{0}/copied'; fi\n\
         echo container\n",
        out.display()
    );
    fs::write(&docker, text).unwrap();
    fs::set_permissions(&docker, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", out.display(), std::env::var("PATH").unwrap());
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/in-docker.sh");
    let output = Command::new(script)
        .arg("true")
        .current_dir(&tree)
        .env("PATH", path)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");

    let copied = fs::read_to_string(out.join("copied")).unwrap();
    assert_eq!(copied, "cp -q - container:/\n");
    let unpacked = Command::new("tar")
        .args(["-xf", "ws.tar"])
        .current_dir(&out)
        .status();
    assert!(unpacked.unwrap().success());
    let mut names: Vec<_> = fs::read_dir(out.join("ws"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, [".gitignore", "added", "changed", "same", "target"]);
    assert!(out.join("ws/target/wanted").is_file());
    assert!(!out.join("ws/target/program").exists());
    assert_eq!(fs::read_to_string(out.join("ws/changed")).unwrap(), "new");
    assert_eq!(state(), before);
    fs::remove_dir_all(&out).unwrap();
}
