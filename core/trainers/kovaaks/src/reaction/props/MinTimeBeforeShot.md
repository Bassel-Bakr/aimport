---
label: Time Before Shot MIN
scenario: none
unit: s
depends on: TargetStrafeOverride, MaxTimeBeforeShot
status: read
rules: C-107
section: Dodge profile
---
How long before the next possible shot of its target the bot turns around, at least. It only does so if that weapon needs 0.4 s or more from shot to shot.
