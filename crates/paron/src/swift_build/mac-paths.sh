# The programs that a script calls by their full path on a Mac. On Linux, each `bash` of a build
# reads this file at its start (BASH_ENV), and a function with such a name comes before the program.

# On a Mac, it is `bash --posix` with the option `xpg_echo`. With `--posix`, there are no functions
# with such names, so a script that has one of the names in it runs without. The other two options
# are parts of `--posix`.
/bin/sh() {
  local text name IFS=$'\n' mode=(--posix)
  # The path of a script, or the script itself after `-c`.
  for text; do [[ $text == -* ]] || break; done
  if [[ -f ${text-} ]]; then text=$(< "$text"); fi
  # The first line names a shell and calls nothing.
  if [[ ${text-} == '#!'* ]]; then text=${text#*$'\n'}; fi
  for name in $(compgen -A function /); do
    if [[ ${text-} == *"$name"* ]]; then
      mode=(-O inherit_errexit -O expand_aliases)
      break
    fi
  done
  bash "${mode[@]}" -O xpg_echo "$@"
}

# `-X` leaves out the extended attributes of a Mac, and `-c` shares the data on its disk. Linux does
# not know these options, and has neither of the two.
/bin/cp() {
  local option options=()
  while [[ ${1-} == -[^-]* ]]; do
    option=${1//[Xc]/}
    [[ $option == - ]] || options+=("$option")
    shift
  done
  command /bin/cp "${options[@]}" "$@"
}

