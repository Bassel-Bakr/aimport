---
label: Outer Aim Penalty Multiplier
scenario: none
unit: –
depends on: OptimalAimFov
status: read
rules: C-108
section: Aim profile
---
How much worse a bot aims beyond `OptimalAimFov`. The error is multiplied by this number, and grows with the distance from the middle of the pad.
