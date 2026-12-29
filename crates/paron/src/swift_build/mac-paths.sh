# The programs that a script calls by their full path on a Mac. On Linux, each `bash` of a build
# reads this file at its start (BASH_ENV), and a function with such a name comes before the program.

# On a Mac, it is `bash`. The options are what that one does under this name.
/bin/sh() {
  bash -O inherit_errexit -O xpg_echo -O expand_aliases "$@"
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

