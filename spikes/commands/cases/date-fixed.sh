# case: date-fixed
date -u -d @0 +%Y-%m-%dT%H:%M:%SZ
date -u -d @86400 +%F
date -u -d '2020-02-29 12:34:56' '+%Y/%m/%d %H:%M:%S %a %j'
date -u -d '2021-03-01 -1 day' +%F
date -u -d '2020-01-31 +1 month' +%F
