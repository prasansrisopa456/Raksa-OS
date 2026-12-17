#!/bin/sh
exec "$(dirname "$0")/../lock.sh" "$(dirname "$0")" samba samba-client
