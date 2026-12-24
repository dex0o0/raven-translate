#!/bin/sh
[ "$#" -eq 6 ] || exit 41
[ "$1" = "stdin" ] || exit 42
[ "$2" = "stdout" ] || exit 43
[ "$3" = "-l" ] || exit 44
[ "$4" = "eng+fas" ] || exit 45
[ "$5" = "--psm" ] || exit 46
[ "$6" = "6" ] || exit 47
payload="$(cat)"
[ "$payload" = "test-image-payload" ] || exit 48
printf 'recognized text\n'
