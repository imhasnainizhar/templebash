# case: sh-set-euo-pipefail
set -euo pipefail
echo start
false | true
echo not-reached
