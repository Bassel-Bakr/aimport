---
label: Flick FOV
scenario: none
unit: °
depends on: AimingStyle, FlickSpeed, TrackSpeed
status: read
rules: C-108
section: Aim profile
---
If its target is farther from its view than this, the bot flicks to it. Otherwise, it tracks it.
