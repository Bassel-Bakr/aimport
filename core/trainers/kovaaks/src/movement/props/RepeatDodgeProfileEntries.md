---
label: –
scenario: bot.patterns.weight
unit: –
depends on: RandomizeDodgeProfiles, CooldownTime
status: confirmed
rules: C-055
section: Bot
---
With random movements, the same one can come again at once, unless it has a cooldown. Without this, each movement comes once before any
comes again, so all come equally often, whatever their weights are.
