#!/bin/sh
exec "$(dirname "$0")/../lock.sh" "$(dirname "$0")" radicale3 python3-bcrypt
