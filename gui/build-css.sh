#!/bin/sh
set -e
cd "$(dirname "$0")"
TAILWIND=${TAILWIND:-tailwindcss}
"$TAILWIND" --input assets/input.css --output assets/app.css --minify
