#! /bin/bash

#  add a calc command to ~/.zshrc
# calc 12.5 * 3 / 7   → 5.357142857142857
_calc() { python3 -c "from math import *; print($*)"; }
alias calc='noglob _calc'


# - noglob stops zsh from treating * as a filename wildcard, so you can type calc 3 * 4 without quotes.
# - Parentheses still need quotes, because the shell interprets them first: calc "(1+2)*3".
