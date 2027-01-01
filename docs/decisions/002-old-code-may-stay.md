# 002: Old code over a limit may stay, but not grow

2027-01-01. On that day, 308 functions in Rust had more than 40 lines and 320 had more than four parameters. If each change of one had to split it first, small fixes would become large. So `./check` compares each function with the version on `master`, and only refuses what is new or has grown.
