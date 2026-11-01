#!/usr/bin/env bash
# Sobe a API e o Nginx no mesmo container. Se um dos dois cair, o container termina e o Render o reinicia,
# em vez de continuar no ar pela metade.
set -u

/usr/local/bin/montador-backend &
nginx -g 'daemon off;' &

trap 'kill -TERM $(jobs -p) 2>/dev/null' TERM INT
wait -n
status=$?
kill -TERM $(jobs -p) 2>/dev/null
wait
exit "$status"
