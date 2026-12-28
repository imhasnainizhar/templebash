# case: fs-chmod-run-script
printf '#!/bin/sh\necho ran\n' > s.sh
chmod +x s.sh
./s.sh
echo "rc=$?"
