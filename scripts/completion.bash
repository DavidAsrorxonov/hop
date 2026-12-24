# bash completion for hop. Uses only compgen/COMP_* (works in bash 3.2).
_hop_complete() {
  local cur="${COMP_WORDS[COMP_CWORD]}"
  local subcmds="add rm list path go tag untag archive unarchive init help"
  COMPREPLY=()

  if [ "$COMP_CWORD" -eq 1 ]; then
    COMPREPLY=( $(compgen -W "$subcmds $(command hop list --names 2>/dev/null)" -- "$cur") )
    return 0
  fi

  case "$cur" in
    -*)
      case "${COMP_WORDS[1]}" in
        add)  COMPREPLY=( $(compgen -W "--force --keep-symlinks" -- "$cur") ) ;;
        list) COMPREPLY=( $(compgen -W "--all --names --json --tag" -- "$cur") ) ;;
      esac
      return 0
      ;;
  esac

  case "${COMP_WORDS[1]}" in
    go|path|archive)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "$(command hop list --names 2>/dev/null)" -- "$cur") )
      fi
      ;;
    rm|tag|untag|unarchive)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "$(command hop list --all --names 2>/dev/null)" -- "$cur") )
      fi
      ;;
    init)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "zsh bash" -- "$cur") )
      fi
      ;;
    add)
      if [ "$COMP_CWORD" -eq 3 ]; then
        COMPREPLY=( $(compgen -d -- "$cur") )
      fi
      ;;
  esac
  return 0
}
complete -F _hop_complete hop