---
label: Damage Reaction: Taking Damage Toggles L/R
scenario: bot.patterns.reaction.change
unit: –
depends on: ToggleLeftRight, DamageReactionThreshold, DamageReactionCooldown, DamageReactionChanceToIgnore
status: read
rules: C-014, C-054
section: Dodge profile
---
A hit makes the bot strafe to the other side.
