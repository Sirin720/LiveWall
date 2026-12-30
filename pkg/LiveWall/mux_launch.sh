#!/bin/sh
# HELP: LiveWall
# ICON: livewall
# GRID: LiveWall

. /opt/muos/script/var/func.sh
SETUP_SDL_ENVIRONMENT 2>/dev/null || true

APP_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
mkdir -p "$APP_DIR/data" "$APP_DIR/videos" "$APP_DIR/thumbs" "$APP_DIR/cache"
cd "$APP_DIR" || exit 1

export HOME="$APP_DIR/data"
export XDG_DATA_HOME="$APP_DIR/data"
export XDG_CONFIG_HOME="$APP_DIR/data"
export XDG_CACHE_HOME="$APP_DIR/data/cache"
export DOTNET_SYSTEM_GLOBALIZATION_INVARIANT=1
export PATH="$APP_DIR:$APP_DIR/tools:$PATH"
export RUST_LOG=info

PIDFILE=/tmp/livewall.pid
HIDDEN=/tmp/livewall.hidden

if [ -f "$PIDFILE" ] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; then
    rm -f "$HIDDEN"
    kill -USR1 "$(cat "$PIDFILE")"
    PID="$(cat "$PIDFILE")"
else
    rm -f "$HIDDEN"
    setsid ./livewall > /tmp/livewall.log 2>&1 < /dev/null &
    PID=$!
    echo "$PID" > "$PIDFILE"
fi

SET_VAR "system" "foreground_process" "livewall"
while kill -0 "$PID" 2>/dev/null; do
    if [ -f "$HIDDEN" ]; then
        break
    fi
    sleep 0.2
done
exit 0
