# case: sh-pipes-pipefail
false | true; echo "rc=$?"
set -o pipefail
false | true; echo "rc=$?"
true | false | true; echo "${PIPESTATUS[@]}"
