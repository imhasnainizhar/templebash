# case: sh-usr-bin-env-shebang
/usr/bin/env true
echo "rc=$?"
printf '#!/usr/bin/env bash\necho shebang-ok\n' > s
chmod +x s
./s
