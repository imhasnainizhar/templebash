#!/usr/bin/env bash
# Installs the Windows setup program silently, runs what it installed and
# uninstalls it again: only the user's settings may stay behind.
#   smoke-setup.sh <dist-dir> <label> <version>
set -euo pipefail
export MSYS_NO_PATHCONV=1 # keeps Git Bash away from the /SWITCHES
setup=$1/templebash-$2-windows-x86_64-setup.exe
want="templebash $3"
app=$(cygpath -u "$LOCALAPPDATA")/Programs/templebash
menu=$(cygpath -u "$APPDATA")/Microsoft/Windows/Start\ Menu/Programs/templebash.lnk
settings=$(cygpath -u "$APPDATA")/templebash/settings.json
silent=(/VERYSILENT /SUPPRESSMSGBOXES /NORESTART)

fail() {
    echo "$*" >&2
    exit 1
}
user_path() {
    powershell -NoProfile -Command \
        "(Get-Item HKCU:\\Environment).GetValue('Path', '', 'DoNotExpandEnvironmentNames')" | tr -d '\r'
}
# This user's entry under "Installed apps".
registered() {
    reg query 'HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall' /s /f templebash /d >/dev/null
}

ls -l "$setup"
[[ ! -e $app && ! -e $menu ]] || fail "templebash is already installed"
before=$(user_path)

timeout 180 "$setup" "${silent[@]}" /TASKS=addtopath
find "$app" -type f -exec ls -l {} +
test -s "$app/licenses/THIRD-PARTY-LICENSES.txt"
test -e "$menu" || fail "no Start menu entry"
registered || fail "not listed under this user's installed apps"
got=$(timeout 30 "$app/templebash.exe" --version | tr -d '\r')
[[ $got == "$want" ]] || fail "--version said '$got', not '$want'"
[[ ";$(user_path);" == *";$(cygpath -w "$app");"* ]] || fail "PATH was not set: $(user_path)"

mkdir -p "$(dirname "$settings")"
[[ -e $settings ]] || echo '{}' >"$settings"
timeout 180 "$app/unins000.exe" "${silent[@]}"
# The uninstaller finishes in a copy of itself, after the call returns.
for _ in $(seq 60); do
    [[ -e $app ]] || break
    sleep 1
done
[[ ! -e $app ]] || fail "uninstall left: $(find "$app")"
[[ ! -e $menu ]] || fail "uninstall left the Start menu entry"
! registered || fail "uninstall left the installed-apps entry"
[[ $(user_path) == "$before" ]] || fail "PATH is '$(user_path)', not '$before'"
test -e "$settings" || fail "uninstall removed the settings"

# Without the option, PATH is left alone.
timeout 180 "$setup" "${silent[@]}"
[[ $(user_path) == "$before" ]] || fail "PATH changed without being asked"
timeout 180 "$app/unins000.exe" "${silent[@]}"
for _ in $(seq 60); do
    [[ -e $app ]] || break
    sleep 1
done
[[ ! -e $app ]] || fail "the second uninstall left: $(find "$app")"
echo "ok: setup"
