//! Keeps a bot that flies up and down between the floor and the ceiling (docs/porting-followup.md, C-076).
//!
//! Nothing solid stops such a flight in Aimbeast. The game looks for a floor and a ceiling once in a frame, and
//! turns the bot around if one is nearer than its range (`AB_M_BOT.txt` L3205-3230). The bot still has to
//! slow down then. A look is only as long as its range for bots of version 1.9 or later (L8508).

#[cfg(test)]
mod tests;
