# Functions of the games that AimPort follows

The simulation is a translation of functions of the games. This list says which ones, so that an update of a game shows at once
what has to be read again. It has no code of the games.

- **Address** is that in the build named above each table.
- **Fingerprint** is a short number made from the decompiled code without its addresses. It stays the same as long as the function
  does the same, also if an update moves it.
- **How to find it** helps when the fingerprint has changed.
- **Read** says how much of it the simulation follows.

**What a test looks for.** `core/tests/listed.rs` fails if a function of a Blueprint of Aimbeast that plays a scenario has no line here, or a function of KovaaKs itself that one of the list calls. It takes the addresses from `140f00000` to
`141500000` for KovaaKs itself, which is only roughly right. A line says that somebody has read the function. It does not prove that the simulation does the same: other tests and `docs/known-gaps.md` are for that.

**Numbers of 32 bits.** Where the rounding of a game decides something, translate its steps with numbers of 32 bits (`f32`) and in the same order. The decompiled text is not enough for that: it leaves out the parentheses in sums and products of floats. `a + b + b` can be `a + (b + b)`
in the machine code, and `n * d * k` can be `n * (d * k)`. So compare each function on its own with the one of the game, bit by bit and with random numbers, and look into the machine code where both differ. Functions that a library does not export can be called at their address. Such programs and all files of the games stay outside of the repository.

After an update, decompile the new build into `decompiled/` (never into the repository) and run:

    python scripts/game_functions.py find decompiled/kovaaks-<build>

It lists where each function is now, and marks those as `CHANGED` that nobody has read in their new form. Read these, change the
simulation, and write the new address and fingerprint here (`python scripts/game_functions.py print <folder> <address>`).
Fingerprints only compare builds that the same version of the decompiler has read with the same settings.

## KovaaKs 3.9.16 (build `272222f0`)

The table of the movement component is at `143de0ff8`. "Movement table +0x740" means the function at that place in it.

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141041340` | `bc823adc3d67` | CalcVelocity: speed of a frame | movement table +0x6b8 | `Grip::change` | whole |
| `141042e80` | `379845840cb2` | GetMaxSpeed | movement table +0x408 | `Body::chosen`, `Rules::air_speed` | whole |
| `141042dc0` | `b9dd193e6d39` | GetMaxAcceleration | movement table +0x6e8 | `Stance::acceleration`, `Stance::own_acceleration` | whole |
| `141044200` | `8d8b83a209e5` | PhysFalling | movement table +0x740 | `Walker::fall` | whole, but no root motion. Holding a jump key longer never lifts anybody, because its time is 0 (`142ae8470`) |
| `142b3f7f0` | `0fe2309d989e` | PhysWalking | movement table +0x850, of the engine | `Walker::walk` | whole. All characters can walk off a ledge (`142b2c560`) |
| `142b31800` | `dcee44c93953` | leaves a floor if somebody may, and tells whether that ends the walk of the frame, of the engine | movement table +0x7d8 | `Walker::walk`, `Motor::falls_on` | whole |
| `142b312e0` | `210372814394` | whether somebody may leave a floor, of the engine | movement table +0x838 | - | whole. Everybody may |
| `142b3e4b0` | `d46032251438` | PhysFlying | movement table +0x860, of the engine | `Walker::fly` | whole |
| `142b3b650` | `1c9a76830784` | NewFallVelocity | movement table +0x6a8, of the engine | `Movement::gravity` | whole |
| `142b37db0` | `983b5704401a` | acceleration of the keys in a fall, never longer than the whole one, also with an `AirControl` below 0 | movement table +0x748, of the engine | `Climb::fall`, `Body::blow` | whole |
| `142af9c30` | `d80cef270a5e` | the speed by which the turn of something moves a place on it | called by `142b37fb0`, of the engine | `Blocker::speed_at` | whole |
| `142af9ee0` | `ef54ca55d96a` | the speed of something that somebody stands on, from the first of three places that has one, or for a bone only that of its body | called by `142b37fb0`, of the engine | `Motion::of`, `Lump::body`, `Sway::body`, `Blocker::speed_at` | whole |
| `142af9da0` | `48c249ac3463` | the place around which that turns: its own, or that of a bone | called by `142af9c30`, of the engine | `Blocker::around` | whole |
| `142b8f190` | `66879b400c1c` | the place of a bone, of the engine | called by `142af9da0` | `Hook` | whole |
| `142b460f0` | `d2732635853f` | makes a floor the base of a character, with its part and its bone, of the engine | called by `141043d50` | `Leaper::leave` | whole |
| `142b03580` | `eaf7951085fa` | writes down which part and which bone a hit has met, of the engine | called by `142af11e0` | `Sway::body` | whole for a run of a scenario, which needs: what it says about bones |
| `142e72380` | `3fdcfa5232c1` | works out the mass and the middle of a body, of the engine | called by `142e8b360` through `142e76560` | `skins::core` | whole for a run of a scenario, which needs: the middle |
| `142ea3e40` | `7168f830b2b3` | adds up the shapes of a body for that, all with one density | called by `142e8fda0` | `skins::core` | whole |
| `1434d6d70` | `ac4769e8b0fd` | the same with the place of each shape | called by `142ea3e40` | `skins::core` | whole |
| `1434d9e30` | `d1dc95924752` | volume and middle of a shape | called by `1434d6d70` | `Pad::volume` | whole for a run of a scenario, which needs: balls, capsules and boxes |
| `142b9e7b0` | `aca92594d587` | moves all that hangs on a part with it, and puts it if that was put, of the engine | called by `142b96690` | `Being::hear_put` | whole for a run of a scenario, which needs: that it passes this on |
| `142ea5860` | `a9ff999c61f9` | makes a body for the physics, of the engine | called by `142e776a0` | - | whole for a run of a scenario, which needs: the marks: ways see at once where it is, and what leaves it out of the steps |
| `142e776a0` | `8ecec4391d2e` | makes the bodies of a part, of the engine | called by `142e7d480` and `142e7ec40` | - | whole for a run of a scenario, which needs: when it leaves them out of the steps |
| `142efec30`, `142b8db00` | `373be3852058`, `16d86b18e0f7` | the speed that a capsule has been told | in tables of functions at +0x458, of the engine | `Motion::of` | whole |
| `142b7af10` | - | tells a capsule the speed of its movement | movement table +0x478, not in the decompiled folder | `Motion::tell` | whole [disassembled] |
| `140f0f8b0` | `a3ce49a8a128` | stops a movement and tells its capsule that | movement table +0x438 | `Figure::stand_still` | whole |
| `142e7cfc0` | `f6d44c068dc8` | the speed that the physics has for a body, of the engine | called by `142af9ee0` | `Motion::step` | whole |
| `142e748f0` | `0d4d4335baa2` | tells the physics where a body goes, or puts it there at once, of the engine | only in a table of functions | `Motion::jump` | whole |
| `142ede310` | `5608cce5a48d` | begins a step of the physics, of the engine | has the string "Physics" | `Motion::step` | whole for a run of a scenario, which needs: how long the step is |
| `141043d50` | `13cb0108f1c2` | OnMovementModeChanged | movement table +0x5b0 | `Walker::stand`, `Figure::stand_anew`, `Figure::halt_all` | whole |
| `141045940` | `92245de9187b` | ProcessLanded | movement table +0x778 | `Walker::reach` | whole. +0x388 is 1, so landing always leads to walking |
| `1410458c0` | `a35483913a9e` | mode after appearing | movement table +0x7f0 | `Flight::falls` | whole |
| `141042fa0` | `3ac5e66503d4` | HandlePendingLaunch | movement table +0x658 | `Climb::jump`, `Climb::lift` | whole |
| `141042450` | `5b1b7c98f828` | DoJump | movement table +0x640 | `Climb::jump` | whole |
| `141045c40` | `d65c2b2f1706` | draws the speed of the next jump, always with one random number | called by `14106e900` and `1410717e0` | `Climb::draw_jump` | whole |
| `1410715f0` | `badb9994563d` | puts a profile into the movement component | writes +0x1b4 and +0x1c4 in a row | `movement/read.rs` | whole |
| `1410421c0` | `3f2398702c5e` | tells whether a character that holds its crouch key crouches: not as a ball (kind 2 at the table +0x4c0), and in the air only with `CanCrouchInAir`. Its exception for recordings never counts, because nobody asks then (`141045bf0`) | called by `14106bb80` | `Climb::bow` | whole |
| `14106bb80` | `7b910288f85c` | HandleCrouch | Blueprint `FPSCharacter`, event tick | `Climb::bow` | whole |
| `1410747b0` | `d0e6fef4f7d5` | stands up, if there is room | called by HandleCrouch | `Figure::stand_up` | whole |
| `141065d70` | `7dca482ed600` | which part of its height a character has while crouching | timeline at +0xc40 of the character | `Stance` of the simulation, `share` in `zones/figure.rs` | whole |
| `14106c810` | `8886f846ebd6` | HandleJump | Blueprint `FPSCharacter`, event tick and jump key | `Used`, `Climb::jump` | whole |
| `14106e900` | `7f314e19b48a` | makes the jump | called by HandleJump | `Climb::jump`, `Body::redirect` | whole |
| `14106c440` | `6630a9d68472` | HandleJetpack | has the string "Jetpack" | `Climb::jet`, `Tank` | whole |
| `141060b10` | `8a3b476a5b62` | flight keys without `UseAerialVerticalFriction` | called by HandleJump for flyers | `Climb::steer`, `Figure::use_wings` | whole |
| `1410620e0` | `0b1e93626994` | flight keys with `UseAerialVerticalFriction`, which let a character fall that goes up, also one without a way of moving | called by HandleJump for flyers | `Climb::steer`, `Figure::use_wings` | whole |
| `14106ce50` | `04ca975d2ee9` | direction of the keys | reads +0xe00 and +0xe04 of the character | `Figure::path`, `way_of`, `way_through`, `weighed` | whole |
| `141045c30` | `d476e8ee4ed3` | lets gravity rest in the next part of a fall | writes 1 to +0xba4 | `Figure::use_wings` | whole |
| `141072160` | `e782648665c0` | SetMoveSpeed | timer of 0.02 s of the Blueprint `FPSCharacter` | `Body::choose`, `Body::is_dragged`, `lead`, `Sprint::factor` | whole, but its factors have 32 bits. Whether the friction of the air always counts is up to the gravity and the flight of the profile |
| `14106fd70` | `7b9e136f0f92` | OnComponentHitCapsuleComponent | bound to the hit event of the capsule | `Figure::arrive` | whole, with `LastVelocity` of the Blueprint |
| `141073510` | `020fae4ecf95` | height of the capsule with the head, and the sizes of the shapes, as a character gets its profile and at each step of crouching | called by `141065d70`, `141065ef0`, `1410717e0` | `Frame::whole`, `Figure::take_height`, `Figure::shrink`, `Figure::is_high` | whole |
| `1414034a0` | - | `GetBoundingBodyHeight`, the height of the body without its head | called by the Blueprint of teleporters [disassembled] | `Arena::teleport` | whole |
| `141069620` | `baa5d47557db` | height of the body with its head while crouching | called by `14103a900` | `Being::heights` | whole |
| `14106e520` | `ac0175978da5` | whether a character has room at a place, without the body or the model of another one | calls `142d36520` with 1.5 times the radius at +0x6f8 | `Arena::is_clear` | whole |
| `141042480` | `1aa3196b408f` | own frames of a character, also of a dead one | called by `141045dc0`, the tick of the movement | `Tick`, `Figure::go`, `Figure::rest` | whole |
| `141040e70` | `8809a1bc81c4` | first values of the movement of a character: at most four own frames at once | writes 4 to +0xb38 | `numbers.rs`: `ZonesTick` | whole for a run of a scenario, which needs: that number |
| `141045b80` | `3af0be69b6a4` | limits of the length of these frames, the only thing that a new profile changes about them | called by `1410715f0` and `1410717e0` | `movement/read.rs`, `Run::keep_time` | whole |

### Bodies among solids

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `142b4b130` | `b1eacd19af4d` | moves by the mode of the movement | movement table +0x638, of the engine | `Walker::act` | whole |
| `141043640` | `41ec7599946c` | MoveAlongFloor | movement table +0x888 | `Walker::advance` | whole |
| `142b4b790` | `933760f9715e` | StepUp | movement table +0x700, of the engine | `Walker::step_up` | whole |
| `142b31240` | `800328234e92` | tells whether a body can step up on something | movement table, of the engine | `Walker::climb` | whole |
| `142b33de0` | `431f39896d64` | looks for a floor with a capsule and a line | movement table, of the engine | `Walker::probe`, `Walker::line` | whole |
| `142b7a850` | `eabb9e1b223d` | the way along two sides | called through the movement table, of the engine | `Walker::turn`, `between` | whole |
| `142b34a30` | `d80b64f9101d` | the way along a side, which in a fall leads no farther up | movement table +0x4b0, of the engine | `unboosted` | whole |
| `142b36920` | `1172d8f0a35c` | FindFloor: how deep somebody looks for a floor | movement table +0x8c0, of the engine | `ground.rs`: `Gait::floor`, `Figure::begin_to_walk` | whole. It finds nothing for a body that nothing can touch. It never takes the last floor again without a look (+0x38d, `142b2c560`), and looks for no second one beside an edge, because the radius for that is 0 (`142b38c00`) |
| `142b38c00` | `822ade39dbbb` | how near an edge a body falls off it, of the engine | called by `141044200` | - | whole. Neither the code nor the Blueprint `FPSCharacter` sets +0x1dc, so it is 0, and what `141044200` and `142b36920` do with it never happens |
| `142b48b70` | `89dfd19f8cb4` | slides along a wall while walking | only in a table of functions, of the engine | `ground.rs`: `Walker::slide` | whole |
| `142b79190` | `b7a74d07c199` | slides along what is in the way, up to two times | called by `142b48b70`, of the engine | `ground.rs`: `Walker::slide` | whole |
| `142b4c7e0` | `24ec549a44a4` | keeps a slide up to the height of a step | only in a table of functions, of the engine | `ground.rs`: `Walker::turn` | whole |
| `142b6e5d0` | `5f1ed1e41bc9` | moves a body, and sets it back a little when something is in the way, of the engine | has the string "MoveComponentTime" | `Walker::shift` | whole |
| `142b78d80` | `1ea4591ca87a` | moves a body by a sweep | called by `142b6e5d0`, of the engine | `Walker::shift` | whole |
| `142b81740` | `a132a352f38e` | ends the group of moves of a frame | called by `142b3c470`, of the engine | `Ground::tell` | whole |
| `142b8c3c0` | `e9faa812ecfc` | tells what the body touched and met in it, and the physics where it is now | called by `142b81740`, of the engine | `Ground::tell`, `Walker::was_put` | whole |
| `142b94650` | `1cbfabf74420` | hands that over to the movement around it, unless the body is where it was | called by `142b8c3c0`, of the engine | `Walker::step_up` | whole for a run of a scenario, which needs: the part about putting a body |
| `142b96690` | `afefb190600a` | remembers during a movement whether something has put the body | called by `142b8c3c0`, of the engine | `Walker::was_put` | whole |
| `142b5ed80` | `192f4e765f77` | tells both sides of a hit about it | called by `142b8c3c0`, of the engine | `Ground::tell`, `Arena::run_into` | whole |
| `1429f3ac0` | `f0a9e86fb2c9` | turns the direction of a hit around for the one that did not move | called by `142b5ed80`, of the engine | `Figure::be_hit` | whole |
| `1429ff9f0` | `5ee751c412e1` | tells whoever listens to a hit | called by `142b5ed80`, of the engine | `Arena::run_into` | whole |
| `142b742c0` | `07f8ed1a47df` | moves a body, and gets it out of solids first | called by `142b3e4b0`, `141044200`, of the engine | `Walker::go` | whole |
| `141045870` | `e9e85654bc54` | gets out of solids, and notes it | movement table +0x4a0 | `Walker::get_out` | whole |
| `141043190` | `4b2a9dea09ab` | the way out of solids of bots | called by `141045870` | `Walker::resolve` | whole |
| `142b73e10` | `3f4dc5867c06` | the way out of solids of players | called by `142b42c60`, of the engine | `Walker::resolve` | whole |
| `142b39cd0` | `abd4da6af213` | tells where a body can land | movement table +0x8e8, of the engine | `Walker::can_land` | whole |
| `142b475f0` | `b494a8a9f3c0` | looks for a floor beside an edge | movement table +0x8f0, of the engine | `Walker::edge` | whole |
| `142b3a2b0` | `c7583c5553aa` | keeps the keys from pushing up a side | movement table +0x768, of the engine | `limited` | whole |
| `142b393c0` | `3eaf7b7d8001` | keeps slides from getting higher | movement table +0x8a8, of the engine | `unboosted` | whole |
| `142af11e0` | `24a25d37fa03` | makes a hit out of what the physics tells | calls `142b198e0`, `142b1a870`, of the engine | `Body::hit` | whole |
| `142af0d30` | `90ef07461628` | hit of what begins inside of something, of the engine | called by `142af11e0`, of the engine | `Body::hit`, `Body::exit`, `Body::graze`, `Stop::around` | whole |
| `142b17780` | `cad174af381e` | way out of what a body only touches, of the engine | called by `142af0d30` | `Body::way_away` | whole for a run of a scenario. The part for blocks without a filling |
| `142b172b0` | `58c6b3845ba1` | the same with a larger body, of the engine | called by `142b17780` | `Body::way_away`, `Body::way_out`, `Capsule::grown` | whole for a run of a scenario, which needs: the part for capsules and balls |
| `142ed0950` | `ceb1aeb70491` | which kind of tree the library builds for the bodies of a scene | of the engine. Its twin in Aimbeast is `142ee4eff` | `Order` | what it says about the trees |
| `142b80af0` | `9a4a89260475` | sets that a part of an object can move, as those of blocks do | of the engine | - | whole for a run of a scenario, which needs: that part |
| `141081530` | `4a31ede8e112` | puts the owner of an explosion before all others that it hits | called by `14108aca0` | `Arena::blow_up` | in part: the game also changes the order of all others by its sort (docs/known-gaps.md) |
| `142ae72c0` | `9db267d76571` | sorts the hits of a way by the time | of the engine | `Pile::arrange`, `may_stay` | whole |
| `142ae6550` | `0f29c00e094c` | makes hits of what the library of shapes found on a way, and has them sorted | called by `142b0b9c0`, of the engine | `Ground::meet`, `Arena::trace` | whole |
| `142b0a7e0` | `c40c05a13d70` | asks the library of shapes for all that a line meets, of the engine | called by `142b23930` | `Part::strike` | whole for a run of a scenario. Up to the question. One of at most 10⁻⁸ cm meets nothing |
| `142ae6db0` | `3b3201c46c93` | the same with a heap, by the same order | called by `142ae72c0` | `Ground::meet`, `Pile::arrange` | whole |
| `142b80c70` | `76464dc1c54e` | first values of a shape without a mesh, such as a box: it touches all kinds of the engine | of the engine | `touch` | whole for a run of a scenario, which needs: that |
| `14094ba30` | `46f1071c2e34` | makes a turn out of three directions, and none out of those that are nothing or no numbers | called by `1415564b0` | `Frame::least` | whole |
| `142b6fcc0` | `2f4c694d512d` | makes the body of an object, whose scale is at least a little if it has none on all axes | of the engine | `made_scale` | whole for a run of a scenario, which needs: what it says about scales |
| `142b58fe0` | `03fccd780bc3` | tells whether a character can stand and step on something, which may ask its owner | of the engine | `Trunk::stop` | whole |
| `14111a470` | `d28614fb05b4` | puts the mesh of an object where a box is, and as large | called by `141118900` | `Frame::least` | whole |
| `142b17630` | `f4474cb30bc4` | asks the library for the way out of one shape, with 10⁻⁴ cm more | called by `142b172b0` | `Body::way_away`, `Body::way_out` | whole. The way out has a direction even if it has no length |
| `142eb3d40` | `7b72e19e899b` | whether a body reaches into another one, and the way out of the first shape that it is in | called by `142eb3c70`, `142eb3d30`, of the engine | `Obstacles::squeeze` | whole for a run of a scenario. Not which shape is the first |
| `142e9f330` | `d730ee0af614` | way of a body against another one, shape by shape | called with the flags 0x607, of the engine | `Obstacles::hit` | whole for a run of a scenario, which needs: only its call of the library |
| `142b1a550` | `85ff6b172b90` | triangles that a body touches, of the engine | called by `142b1a3a0` | `Body::ahead_of` | whole |
| `142b086b0` | `991ecd78eb53` | which of these triangles a body is in front of, of the engine | called by `142b1a550` | `Body::ahead_of` | whole |
| `142b198e0` | `a63e2b942aa6` | side of a box that was hit | called by `142af11e0`, of the engine | `side` | whole |
| `142b19d80` | `87e1d31da3c4` | side of another full body that was hit | called by `142af11e0`, of the engine | `side` | whole |
| `1423200c0` | `75ede2387b23` | which side that is | called by `142ae6350`, `142ae6550`, of the engine | `side` | whole |
| `142b1a870` | `2fd294fc81e4` | side of a body of triangles that was hit | called by `142af11e0`, of the engine | `Body::side` | whole. Which triangle was hit comes from the library (`18010ebd0` there) |
| `142b7b730` | `9e10f83c9bed` | tells what a body comes to and leaves | calls `142b578e0`, of the engine | `Object`, `Arena::pass_by` | whole. What a body already touches as it moves counts too, unless it knows that yet (`142b513b0`) |
| `142a08820` | `39e055905425` | whether anything can touch a thing, of the engine | calls `142a0d6e0` | `Arena::touch` after a death and as an ability hides somebody | whole for a run of a scenario, which needs: that all of its touches end and begin with it |
| `141042b60` | `c9a3ae0277ce` | speed to which a jump adds its own | called by `14106f620` | `Figure::kept_speed` | whole |
| `142afe2c0` | `d4af391eb862` | clears the counters of jumps that only the engine uses when the mode changes | character table +0x830, of the engine | - | whole. `AirJumpLeft` of the game stays (`142b01d60`) |
| `14136c7a0` | `6105410518f2` | gives bots their size | called by `14136a060` | `Being::adapt`, `Adapted::size` | whole |
| `142b9bb20` | `e1ec8bbb4bbe` | size of a part in the world, of the engine | called by `14136c7a0`, `14106fba0` | `Figure::resize`, `Piece::shrink` | whole |
| `142b9a570` | `bf15104467a4` | size of a part compared to what it hangs on, of the engine | called by `142b9bb20` | `Figure::resize`, `Arena::adapt` | whole |
| `142b17120` | `aedd8d9d39dc` | shape with which a body moves, of the engine | called by `142b6e5d0` | `ground::body` | whole |
| `142b10840` | `7ebb97fec4c7` | the same for each shape of a body, of the engine | called by `142b16d20` for `142b17120` | `Arena::trace` | whole. A projectile has one shape |
| `142b0b4b0` | `9e8c322282a8` | asks the library of shapes for all that one of these meets, of the engine | called by `142b10840` | `Arena::trace` | whole. Like `142b0b9c0` |
| `142e8a520` | `5dc84da4ccce` | gives a body another scale if that is not nearly the same, of the engine | called by `142b707a0` when an object is moved or scaled | `with_least_scale`, `growth::takes` | whole |
| `142e731e0` | `37dd0e1307ae` | gives the shapes of a body its size, of the engine | called by `142e76640` | `ground::body`, `Limb::resized`, `with_least_scale`, `taken_scale` | whole |
| `142b26770` | `7318786a9a40` | gives a capsule its sizes, and its body the present scale, of the engine | called by `141073510` and `141060350` | `Figure::shrink`, `Figure::grow` | whole |
| `142bc4230` | `4b211b5ceb22` | the same for a ball, of the engine | called by `14103c790`, `14103db50`, before these hang it on the character | `Skills::resize` | whole |
| `142b23f20` | `5d12e075ed90` | takes the body of a part away and makes it anew, of the engine | called by `142b9a920`, `142b60b40`, `142e85810` | `Skin::embody`, `Piece::begin` | whole |
| `142e89a80` | `9d27267e1a37` | takes a body away, which forgets its owner, of the engine | called by `142b6feb0` | - | whole for a run of a scenario, which needs: that it forgets it |
| `142b17ba0` | `2a756acfb158` | makes the body of a part if it should have one, of the engine | called by `142b23f20` | - | whole |
| `142b78b60`, `142e7ae30` | `2d6b768bee5c`, `1664270ac3fa` | whether a part should have a body, and what its collision is, of the engine | called by `142b17ba0`, `142b60b40` | - | whole. A body with an owner has none while the character cannot be touched, one without an owner has what is set for it |
| `142f8cf50` | `b715ea51b050` | makes the bodies of a mesh with bones, of the engine | called by `142f8eec0` | `Skin::grow` | whole for a run of a scenario, which needs: with which scale |
| `14104eb80` | `3dea7e5846d5` | forgets the parts of the last model that show hits (`ResetCustomPrimitiveMeshComponents`, `14104ebc0`), and takes away what hung on it (`ResetTemporaryActorComponents`, `14104ebf0`) | called by `1410705b0`, by way of `1413bba60` and `1413bbac0` | - | whole, nothing of that is part of a run |
| `1410637a0` | `3dc4e44809df` | whether the models that the player chooses do not count (`AreCharacterSkinOverridesDisabled`): in a challenge with `DisableCharacterSkinOverrides` | called by `141068790`, `1410688d0`, `141066370` | - | whole |
| `14103c790` | `ce85862e0ff5` | the ball of a melee hit | has the string "&AMeleeAbility::HandleBeginOverlap" | `Figure::ball` | whole |
| `14103db50` | `743937c1e9e6` | the ball of a dash | - | `Figure::ball` | whole |
| `142b34b30` | `5dd016ffb5b4` | takes away what leads up or down from the keys of somebody on the ground or in a fall, of the engine | only in a table of functions | `Figure::be_pressed` | whole |
| `142b34bc0` | `da8f3f197faa` | acceleration by the keys, and how much of a whole key they are (0x1410423e0), of the engine | only in a table of functions | `Figure::be_pressed` | whole for a run of a scenario, which needs: that part |
| `1410423e0` | - | how much of a whole key the keys are: the length of +0xb98, 1 if that is within 0.0001 of it, or 0 if it is no more than 0.0001 | movement table +0x5a0, not in the decompiled folder | `Body::pressed` | whole [disassembled] |
| `142b372b0` | `f668421aa230` | sweeps an upright capsule or box to a floor, of the engine | only in a table of functions | `Gait::floor` | whole for a run of a scenario, which needs: the turn, and the capsule |
| `142afa770` | `c3336950a1e9` | radius and half of the height of a character, whatever its turn is, of the engine | only in a table of functions | `Walls::sees` | whole |

### Abilities

An ability is an object with its owner at +0x240 and the settings for bots at +0x280. The controller of a bot has the character at +0x508 and its target at +0x518.

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `1410294b0` | `2cb70a5a577a` | starts all timers of a bot at the start of a run | the only one that sets +0xc61 | `Arena::lead_in`, `wishes.json`: `block` | whole |
| `1410322c0` | `a7fed8387037` | begins with a controller: its bot or its rotation, its character, and what it does with that | called by `1410294b0` | `Arena::lead_in`, `Being::load_again` | whole. A bot of a rotation gets its first profile once more by that |
| `141034450` | `eb1d290cd3d4` | makes the character of a controller | calls `14106f7a0` and `141072150` | `Being::new`, `Arena::lead_in` | whole |
| `142be3c60` | `c206aacd7129` | lets a controller take a character, of the engine | called by `141034450`, leads to `142be3990`, `141070220` and `142e81e30` | `Being::be_led` | whole for a run of a scenario, which needs: only that it sends `ReceivePossessed` (`1431f1500`) |
| `14106f850` | `4080ed644987` | loads the profile that the controller of a character names | called by `LoadProfileFromCurrentScenario` (`141406750`) and `14109f8b0` | `Being::be_led` | whole |
| `142a03020` | `ae4f49005961` | lets the parts of a new thing begin, and moves it to a free spot before that, of the engine | asks `142d45350` | `Arena::bear` | whole for a run of a scenario, which needs: the free spot |
| `1410300e0` | `f960e04d3344` | tells the controller of a bot that it has changed its weapon | called by `141080570` | - | whole. Its animation does not hear of it |
| `141063870` | `2f354eba04fe` | a character begins to play | character table +0x330 | `Arena::begin_times` | whole for a run of a scenario, which needs: what it does in a run: its Blueprint sets two timers |
| `141032c70` | `f24fd3331c6d` | starts all timers of a new character | called by `14102ad60` | `Arena::lead_in`, `Arena::give_way` | whole |
| `14102f7a0` | `8075519a540f` | what a bot starts again after a death | called by the respawn | `Arena::appear`, `Pilot::appear`, `Pilot::have_appeared`, `wishes.json`: `again` | whole |
| `14102fd40` | `72d2f21d3462` | timer of the tries | uses `AbilityUseTimer` at +0x430 | `wishes.json`: `load`, `plan_try` | whole |
| `14103a640` | `61e9a26cf461` | whether a bot wants to use abilities | draws against +0x434 | `wishes.json`: `wish` | whole |
| `14102dfb0` | `be5c25a8c9d9` | lets a controller try the ability at a place again | timer of `141039790` | `abilities.json`: `open` | whole. There are four such marks, which `141023ce0` makes with the controller |
| `141039790` | `58160b260ab0` | tries all abilities | loops over +0x250 of the abilities | `Arena::each_skill`, `wishes.json`: `try`, `abilities.json`: `try` | whole |
| `140d0dd60` | `870c09610f6e` | limits of its own health | called by the try | `abilities.json`: `try` | whole |
| `140d0dd40` | `82b3f3aa9ac2` | on the ground or in the air | called by the try | `abilities.json`: `try` | whole |
| `140d0df20` | `e3358d0f9c25` | limits of the health of the target | called by the try | `abilities.json`: `try` | whole |
| `140d0dd90` | `d0439b761f29` | limits of the distance | called by the try | `abilities.json`: `try` | whole |
| `140d0ddb0` | `5bdcecc06a2e` | limit of the angle | called by the try | `abilities.json`: `try` | whole |
| `1410a4b10` | `70a9970509d4` | whether a line is free | called by the try and by melee hits | `Actor::sense` | whole |
| `14102a1f0` | `277526853172` | death of a bot | called by the death of its character | `Arena::give_way`, `Figure::halt_all`, `Pilot::die`, `Pilot::start_anew` | whole |
| `14102ad60` | `d9aaf271a03f` | next bot of a rotation | called by `14102a1f0` | `Being::turn_over`, `Skills::turn_into` | whole for a run of a scenario, which needs: the abilities |
| `141053330` | `2ce514b40f06` | makes the abilities of a character | compares with "abilmov" and the like | `play/abilities.rs` | whole |
| `141052e30` | `a0a6605b4927` | lets the old ones end after 0.01 s and forgets them | called by `141053330` | `Skills::turn_into`, `Being::turn_over` | whole |
| `142a09d50` | `7c6511c513ea` | how long something still exists, of the engine | called by `141052e30` | `Clock::Relic` | whole |
| `1429f2780` | `020668a0f67f` | removes something from the world, of the engine | called by `142a01280`, `141040bd0` | `Arena::lose_skill` | whole |
| `142d429e0` | `3dea3d963c84` | the same, step by step, of the engine | called by `1429f2780` | `Arena::lose_skill` | whole, without the network |
| `142a06090` | `a1ce8e952109` | switches the steps of something in a frame on or off, of the engine | called by `142d429e0` | `Skills::lose` | whole |
| `142a01bd0` | `e0370ed60469` | ends the parts of something and marks them as gone, of the engine | called by `142d429e0` | `Swings::lose` | whole |
| `142b59570` | `87ea7ed89ebe` | ends all touches of a body on both sides, of the engine | called by `142b6fc60`, which `142a01bd0` calls for each body | `Swings::lose`, `Arena::touch` | whole |
| `1429f3050` | `84c7ce5f12a4` | what something does at its end, of the engine | tables of the abilities, +0x538 | `Skills::lose`, `Swings::lose`, `Trails::lose` | whole |
| `141040bd0` | `f16573b1f9ec` | the same for an ability that shoots, whose weapon goes too | table of these abilities, +0x538 | `Arms::lose_gun`, `Arena::forget_weapon` | whole |
| `1410897d0` | `db6d6fae8b3c` | what a weapon does at its end | table of the weapons, +0x538 | `Arms::lose_gun` | whole. Besides `1429f3050` it only ends the particles of `14108f5c0` (+0x278), which are nothing but a look |
| `14108f5c0` | `340945c76ce2` | shows the way of a shot by particles between two places, with a colour, a size and a time | called by `14108f860`, `141095ad0`; `14108b880` moves its ends | - | whole. Only a look: `14108c580` picks one of the five effects `Particle Trace - …`, and nobody listens to what they meet |
| `142de6810` | `620bef7fe40a` | first values of particles (`ParticleSystemComponent`), of the engine | called by `142c77d70`, which `142c94fb0` calls for `14108f5c0` | - | whole for a run of a scenario. Nothing to play: they have the collision `NoCollision` (`142f0c220`) and notice no touches (`142b76950`) |
| `141054b00` | `c84b72c80afa` | an ability that does nothing | called by `141053330` | `Deed::Nothing` | whole |
| `1410550e0` | `66d1a43ffd9a` | charges come back | tick of an ability | `abilities.json`: `frame` | whole |
| `1410532f0` | `54576ec10849` | a kill gives charges back | tells all abilities about a kill | `abilities.json`: `kill` | whole for a run of a scenario, which needs: nobody tells the simulation about kills of bots yet |
| `141054810` | `ef6c7d4a6ce0` | takes a charge, waits for `DelayAfterUse` | called by each ability as it begins | `abilities.json`: `use` | whole |
| `141053b70` | `7061b6715d4f` | lets go of the key of an ability that begins | called by `141054810` | `Skills::spend` | whole |
| `14106df80` | `b9cb3cec3534` | whether a recording uses the abilities | called by `141053b70`, `141053b10` | `Deck::casts` | whole |
| `1410547d0` | `3fa6515fd819` | begins an ability, if it is ready | called by the try | `abilities.json`: `use` | whole |
| `14102cc10` | `1c16adbca133` | tells a bot about a hit | called by the damage of a character | `Actor::hit` | whole for a run of a scenario, which needs: the abilities |
| `141054270` | `45ffc0e35d0e` | adds up the hits | called by `14102cc10` | `abilities.json`: `hit` | whole |
| `14103f120` | `733b2702fce0` | begins a dash | table of the movement ability | `Figure::obey_dash`, `Figure::begin_dash` | whole. It also asks `14139da40` and `14139da80`, which only say no in the mode for experiments (`14139dae0` for weapons of abilities) |
| `14103e890` | `95cd07feab6d` | frame of a dash | timeline of the movement ability | `Actor::go_on` | whole |
| `14103e310` | `d0a96e68a993` | speed of a dash | called by the two above | `Actor::stride` | whole |
| `14103e3d0` | `7670c0031185` | direction of a dash | called by `14103e310` | `Actor::way_of` | whole |
| `14103d940` | `d4254d35d303` | end of a dash | timeline of the movement ability | `left` | whole |
| `14103deb0` | `ade9ee0ebe32` | a wall ends a dash | bound to the hit event of the capsule | `Figure::collide`, `Figure::halt` | whole |
| `141070990` | `47b30110033a` | gives keys, view and gravity back | called at both ends of a dash | `Actor::free_from_dash` | whole |
| `14106db20` | `795e55ba9ef3` | key ahead or back | reads +0xe1a and +0x7a8 | `Spell::keys`, `lead`, `weighed` | whole |
| `14106dc80` | `37f36b332920` | key to the sides | reads +0xe1a, +0xd95 and +0x7a8 | `Spell::led`, `lead`, `weighed` | whole |
| `1410407d0` | `a4304a618239` | begins a sprint | table of the sprint ability | `Actor::obey_skill` | whole |
| `141040760` | `7e769197313d` | ends it | timer of `1410407d0` | `Actor::obey_skill` | whole |
| `141073850` | `fd3af5493de5` | puts a sprint into the character | called by the two above | `Spell` | whole |
| `141064380` | `850105ba45e5` | ends a sprint by the keys | called by SetMoveSpeed | `Figure::sprint` | whole |
| `141040af0` | `b0f971635d82` | the key of an ability that shoots is let go of | table of that ability +0x640 | `Figure::let_go`, `arms.json`: `ability_release` | whole |
| `141053ff0` | `98e972c14d48` | the controller lets go of the key of an ability | sets +0x260 and +0x270 of the abilities to 0 | `Figure::hold_skill`, `Skills::press` | whole |
| `141054050` | `769454277274` | a recording lets go of it | only sets +0x260 to 0 | `Figure::press_skill` | whole |
| `141052d50` | `c51336562819` | the keys are as the controller holds them again | called by `141049250`, `141049300` | `Figure::free_skills`, `Arena::hold` | whole |
| `14106c3d0` | `aa8c0e5514e5` | gives health back | called by `14103f120` | `Actor::heal` | whole |

What begins an ability after a hit (`141054c90`, the timer that `141054270` sets) is not in the decompiled files. It was read as machine code, so it has no
fingerprint: it does the same as `1410547d0`, without the limits of a try.

Neither are two short functions in the table of the sprint ability: `1410405b0` at +0x640 ends a sprint as its key is let go of (`Figure::let_go`), and `1410405e0` at +0x670 as its character pulls the trigger (`Figure::pull_trigger`).
Both jump to `141040760`. `1410954d0` lets go of a trigger in `141040af0` as everywhere else.

The order within a frame is in the Blueprint `FPSCharacter`, event `ReceiveTick`: it notes the last speed and whether the character
was on the ground, then moves by the keys, jumps, crouches, uses the jetpack, brakes a character that is too fast, and gives back the
jumps in the air to one that is on the ground. The whole order of a frame is in C-107 of docs/porting-followup.md.

### The arena

These belong to the arena, which plays whole scenarios (docs/porting-followup.md, C-107 to C-109). The rule files are in `constants/kovaaks/`.

#### The controller of a bot: movement

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141038ae0` | `b27f2e68ccd3` | tick of the controller of a bot | only in a table of functions | `Arena::lead`, `Arena::steer`, `pilot.json`: `frame`, `targets.json`: `follow` | whole |
| `1410392f0` | `bc0dcc59efc9` | gives the keys to the character | called by `141038ae0` | `Figure::be_led`, `Figure::walk_again` | whole |
| `141037730` | `e20b90ce718d` | next dodge profile | called by `141031a00`, `141032c70` | `Habits::next`, `Pilot::begin` | whole |
| `141037a80` | `d54c15ccb29a` | next dodge profile that does not mimic | - | `Habits::other` | whole |
| `141034bd0` | `19542db9124b` | leaves out the profiles that rest | called by `141037a80`, `141037730` | `Habits::is_resting` | whole |
| `14103a6d0` | `0160e5374f9b` | counts these rests down | called by `141038ae0` | `Habits::pass` | whole |
| `141034630` | `85e21d682f8b` | begins such a rest | called by `141037730` | `Habits::rest` | whole |
| `1410a63e0` | `b0c92dc73bfe` | draws one of a list by weights | called by `14102ad60`, `141037a80` | `weighed`, `Dice::draw` | whole |
| `141035600` | `cfe12edd3eaf` | begins a dodge profile and its recording | called by `14102f7a0`, `141037a80` | `Pilot::change` | whole |
| `141031a00` | `352fd88931d7` | starts the times of a dodge profile | called by `14102f7a0`, `141037a80` | `pilot.json`: `start_clocks` | whole |
| `1410350a0` | `82cb9c82ccee` | ends the times for jumping and crouching | called by `14102a1f0`, `141035600` | `pilot.json`: `pause_keys` | whole |
| `14102af60` | `3f460ed45b93` | ends the reaction to the sight of the player | called by `14102a1f0` | `pilot.json`: `forget` | whole |
| `141039c40` | `a5733adfc10a` | keys for the path | called by `141038ae0` | `pilot.json`: `lead`, `press` | whole |
| `14102a330` | `9ee9207cce4b` | looks whether a waypoint is reached, each 0.1 s | called by `14102f7a0`, `1410367b0` | `Pilot::see_point`, `pilot.json`: `visit` | whole |
| `1410316f0` | `ddf334f9259e` | goes to a waypoint | called by `14102a330` | `pilot.json`: `go_to` | whole |
| `141031510` | `5f9d96e7f566` | begins the pause at a waypoint | called by `1410316f0` | `pilot.json`: `go_to` | whole |
| `14102e090` | `cf93d6f5d825` | ends that pause | timer of `141031510` | `pilot.json`: `go_on` | whole |
| `1410390f0` | `adfb27ea8902` | looks whether something blocks the bot, each 0.02 s | - | `pilot.json`: `notice`, `Figure::speed_square` | whole, and run |
| `141030280` | `665b864d65bf` | presses the jump key by chance, or lets go of it | called by `141035600` and others | `pilot.json`: `jump` | whole |
| `14102c920` | `cc9978cc79f2` | the same for the crouch key | called by `141035600` and others | `pilot.json`: `crouch` | whole |
| `141029060` | `863ce2ff3ca2` | presses the keys for jumping and crouching in turns | called by `14102a1f0`, `141032c70` | `pilot.json`: `alternate` | whole |
| `14102fc20` | `4a425a7a7f75` | first direction ahead or back | called by `14102f7a0`, `141035600` | `pilot.json`: `first_ahead` | whole |
| `14102fcb0` | `b6f559541b3c` | first direction to a side | called by `14102f7a0`, `141035600` | `pilot.json`: `first_aside` | whole |
| `1410270a0` | `b84a4fe9d15b` | begins the time until a bot answers a key of its target | called by `1410391e0` | `pilot.json`: `mirror` | whole |
| `141035f80` | `b40faa642d89` | answers it | called by `1410270a0` | `pilot.json`: `answer_keys` | whole |
| `141036470` | `dc2b61b40a77` | learns the key that the target holds | called by `141035f80` | `pilot.json`: `learn` | whole |
| `1410333f0` | `645e78c7da7a` | what `CounterStrafeOnCollision` does at walls | only in a table of functions | `Figure::bump`, `pilot.json`: `collide` | whole |
| `141035ca0` | `ab1eadb2d0ac` | corrects the aim when the bot goes another way | - | `Aim::swerve` | whole |
| `141038470` | `bbbe80ff8b97` | hears a shot of somebody to whom it listens | bound to the shots by `14102ed00` | `Pilot::hear`, `pilot.json`: `hear_shot` | whole |
| `141037de0` | `61d5e26c8ed1` | turns to the other side | called by `141027920`, `14102b8b0` | `pilot.json`: `turn_aside` | whole |
| `14106d320` | `af386b702fe5` | plays the recording of a spawn | only in a table of functions | `Pilot::play_first`, `Arena::play_first` | whole |
| `141048830` | `c060a82a95ee` | starts and stops what plays recordings. A recording that ends always leaves it stopped (`141047440`) | called by `14106d320` | `Deck::play`, `Deck::stop` | whole |
| `142b268b0` | `36ce0738684a` | switches the steps of a part of a character on or off, of the engine: also those of what plays recordings | called by `141049250`, `141048a40` | `Deck::plays` | whole |
| `1410483c0` | `f0080d80a6c5` | the same, for a recording that begins | called by `141048830` | `Deck::play` | whole |
| `141062060` | `1c405b726ba1` | what a bot does after a recording | - | `Pilot::after_track` | whole |

#### Recordings

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `1410493c0` | `b3d9d8ee1b63` | tick of a recording | only in a table of functions | `Deck::step` | whole |
| `141049590` | `408d800283f2` | passes the moments of a recording in a frame | called by `1410493c0` | `Deck::step` | whole |
| `141048c90` | `2315c2f96f09` | begins a recording | called by `141049590` | `Deck::start` | whole |
| `1415566d0` | `173a8c54ed73` | divides a turn into one around an axis and the rest, of the engine | called by `141048c90` | `Lean::twist` | whole for a run of a scenario, which needs: the turn around the axis |
| `141047860` | `cfa9d0a2c5cc` | place and speed between two moments | called by `141049590` | `Track` | whole |
| `141047da0` | `0809d71d1d7c` | view between two moments | called by `141049590` | `Track` | whole |
| `141555880` | `c0d021955200` | turn between two others | called by `141047da0` | `Track` | whole |
| `140d007f0` | `7ef8bdc9bd25` | one key of a moment | - | `Button::pass` | whole |
| `141046830` | `c17f645bd42a` | keys of all moments up to one | called by `141049590` | `Deck::press` | whole |
| `141045dc0` | `62ad89864abf` | tick of the movement: its own frames, or none while a recording sets the places | has the string "p.NetEnableListenServerSmoothing" | `Figure::travel`, `Figure::wait` | whole |
| `141049250` | `10a515ee3595` | end of a recording: the keys count again, and only then its step goes off | called by `141035600`, `141065350` and others | `Deck::end`, `Deck::turn_off`, `Pilot::after_track`, `Arena::hold`, `Arena::free_keys` | whole |
| `141049300` | `4058897b6e25` | end of a recording after its last moment | called by `141049590` | `Deck::stop`, `Pilot::after_track` | whole |
| `141044070` | `cdc7336d0840` | way of moving after a recording | called by `141049250`, `141049590` | `Figure::resume`, `Figure::finds_floor` | whole |
| `142b46a60` | `1b0b224e929d` | sets the way of moving, of the engine | movement table +0x5a8 | `Figure::resume` | whole |
| `141043100` | `a450538edbe7` | whether the character is on the ground, which its recording says while that sets the places | movement table +0x568 | `Deck::stands` | whole |
| `14107e8d0` | `452d5a1949a9` | the trigger is again as its controller holds it | called by `141049250`, `141049300` | `Arena::hold`, `Arena::return_trigger` | whole |
| `14107e9e0` | `9e6e80a7c8ab` | the same for the sights | called by `141049250`, `141049300` | `Arena::hold`, `Arena::use_sights` | whole |

#### A character and its frame

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `14304bf40` | `095e3e54e0b7` | puts a step into the queue, and before it all that it waits for, of the engine | called by `14304b890`, `14304bb50` and itself | `Arena::frame`, `Recorders::find_leads` | whole for a run of a scenario, which needs: order of the queue |
| `14304a670` | `68bf23f3a48a` | adds what is new in a group of the frame, of the engine | called by `14304e390` | - | whole, no place in the queue changes for the characters of a run |
| `143051b80` | `44ee81f02f0f` | lets those live that are no part of a level, if they belong to a world, of the engine. The time of the run and the difficulty belong to none | called by `142d51b00` for its world, and by `142c656a0` without one | `Arena::frame` | whole |
| `143043ff0` | `d3f8a72b5809` | lets the steps go that waited for others, of the engine | called by `1430451b0`, `14304c710` | `Arena::each` | whole for a run of a scenario, which needs: order of the queue |
| `14148f970` | `490cad60fa92` | puts one step into the queue, of the engine | only in a table of functions | `Arena::each` | whole for a run of a scenario, which needs: order of the queue |
| `14148f620` | `89c8b48cb0e9` | adds to the end of the queue, of the engine | called by `14148f7d0`, `14174ae80` | `Arena::each` | whole for a run of a scenario, which needs: order of the queue |
| `14148e1a0` | `60fb9c692ecb` | lets those go that waited for a step that is done, of the engine | called by `1407bbf20`, `1407bc050` and many others | `Arena::each` | whole for a run of a scenario, which needs: order of the queue |
| `1430453c0` | `fa2be0b26f5b` | runs one step with the length of the frame, of the engine | only in a table of functions | `Arena::frame` | whole for a run of a scenario, which needs: order of the frame |
| `142bd2a20` | `2a061b0ba78f` | makes the movement of a character wait for its controller, of the engine | only in a table of functions | `Arena::travel` | whole |
| `142b73050` | `2641ddd6e2d7` | makes a character wait for its movement, of the engine | called by `142b41c20` | `Arena::act` | whole |
| `142b41c20` | `73e13d11f785` | the same for a character with a body, of the engine | only in a table of functions | `Arena::act` | whole |
| `1430421f0` | `f083482fef03` | makes one step wait for another, of the engine | called by `140d76b50` and others | `Arena::each` | whole for a run of a scenario, which needs: order of the frame |
| `142b53dd0` | `5a044aebd11e` | says when movements have their step, of the engine | called by `142b80440` | `Arena::frame` | whole for a run of a scenario, which needs: order of the frame |
| `142b0e110` | `73a4343d56d5` | says when parts of a thing have their step, of the engine | called by `142b53dd0` and many others | `Arena::frame` | whole for a run of a scenario, which needs: order of the frame |
| `1429ff920` | `b65ca6545b35` | says when things have their step, of the engine | called by `1429ebce0` | `Arena::frame` | whole for a run of a scenario, which needs: order of the frame |
| `1429f02f0` | `0ca9e4e36b07` | begins the life of a thing and of its parts, of the engine | called by `1407cf070` and others | `Arena::frame` | whole for a run of a scenario, which needs: order of the frame |
| `14304b890` | `e0878e309768` | puts all steps of a frame into the queue, in the order of their places, of the engine | called by `143050c30` | `Arena::frame` | whole for a run of a scenario, which needs: order of the queue |
| `142a04270` | `b0d25004f586` | gives a new thing its place and its owner, of the engine | called by `142d50550` | `Arena::frame` | whole for a run of a scenario, which needs: the order: first the owner |
| `1429f7680` | `2261d2658c11` | finishes a new thing, whose life begins then if that of the world has, of the engine | called by `142a04270`, `141034450`, `141053330` | `Arena::frame` | whole for a run of a scenario, which needs: the order |
| `141080050` | `0c46cdc546a8` | what holds the weapons gets its owner, and makes the weapons | in the table `143deab50`, +0x448 | `Arena::arm` | whole |
| `14107ee10` | `bfae5f3a56c4` | makes the eight weapons | called by `141080050` | `Arena::arm` | whole |
| `141053c10` | `21e9764981bb` | the same for abilities | in the table `143de2ff8`, +0x448 | `Arena::press_skills` | whole for a run of a scenario, which needs: the order |
| `142c83b90` | `597e3e484290` | starts the match: first the character of the player, then the life of the world, of the engine | in the table `1440ec270` | - | whole for a run of a scenario, which needs: the order |
| `1430d4930` | `b63d5802bfa3` | lets the life of everything in the world begin, of the engine | called through the table, +0x658, by `142c83b90` | -, `Arena::open` | whole for a run of a scenario. Not how the lists of things are sorted |
| `141045bf0` | `79209d004bbe` | ShouldSkipUpdate: whether the event tick of the Blueprint leaves out moving, jumping, crouching, the jetpack and the highest speed down | only in a table of functions | `Arena::travel`, `Figure::act`, `Arena::foresee` | whole |
| `1407cc020` | `05cdda90aaea` | collects everything of a class in the world, of the engine | called by `1430d4930`, `1410a7cd0` and many others | `Arena::open` | whole for a run of a scenario, which needs: the order |
| `1417cc840` | `ff62f8dfb10f` | lists everything of a class and of those below it, class by class, of the engine | called by `1417cec90` and others | `Arena::open`, `targets.json`, `notice` | in part: only the order in the first run, not that after an earlier one |
| `1417c4c50` | `875f32bb39f6` | lists the classes below a class, height by height, of the engine | called by `1417cc840` | `Arena::open` | whole for a run of a scenario, which needs: the order |
| `1417b7900` | `9b74f46e806f` | registers all classes that the start-up functions have put into a list, of the engine | names "ProcessNewlyLoadedUObjects" | `Arena::open` | whole for a run of a scenario, which needs: the order |
| `1417bc430` | `c96596771d09` | lets the classes that wait join the lists, the first one first, of the engine | names "UObjectProcessRegistrants" | `Arena::open` | whole for a run of a scenario, which needs: the order |
| `141136c70` | `f2716a25681b` | lets the controller of the player wait for a part of its own, by `InputLagFrameCount` | names "OverrideEventTick" | - | whole. The setting is 0 by default |
| `142b181d0` | `636feb43b301` | switches a part off, and its step too, of the engine | in many tables of parts | - | whole |
| `142818ee0` | `11076055f5f9` | step of a widget that hangs on a character, of the engine | in the table `1441dfd50`, +0x348 | - | whole for a run of a scenario, which needs: when it switches itself off |
| `141047600` | `5428b504bed4` | lets a recorder wait for the movement of its character | in the table `143de2600`, +0x328 | `Arena::replay` | whole |
| `141048a40` | `3fa07f054a03` | begins a recording, and switches the step of the recorder on | calls the table, +0x350, with 1 | `Deck::play`, `Arena::hold`, `Arena::replay` | whole for a run of a scenario, which needs: when the step is on |
| `141231b50` | `86a63f61d562` | makes a platform for a target of an exercise | called by `141231a70` | - | whole. Only the trainer for flicks makes such platforms, which no scenario does |
| `140d41900` | `445238aebf44` | tells that a scenario was chosen, +0x108. The character of the player loads its profile then | called by `1411ed180`, `1411f27f0` | `Arena::open` | whole for a run of a scenario, which needs: the order |
| `140d41020` | `fe415bbd1e74` | tells that a scenario is loaded, +0x30. The map comes then | called by `1411eb010`, `1411f0c80` | `Arena::open` | whole for a run of a scenario, which needs: the order |
| `14109f560` | `5f615c8fd942` | loads the map of a scenario for free play, if it is a challenge | the state of the game signs it up in `14109eef0` | `Arena::open`, `Prelude` | whole for a run of a scenario, which needs: the order |
| `14125aef0` | `081d11a43764` | makes the targets of an exercise with their brains | called by `14123a080` and others | - | whole. Only the trainer for flicks makes such targets, which no scenario does |
| `1430b1eb0` | `39e3902d3a2c` | starts the world: first the match, and then it tells everybody (+0x640), of the engine | calls the table of the game mode, +0x6b8 | - | whole for a run of a scenario, which needs: the order |
| `14109eef0` | `e9a4db638d09` | begins the life of the state of the game, which signs up for the events that load the map | in the table `143dedbf8` | `Arena::open` | whole for a run of a scenario, which needs: the order |
| `1411ed180` | `00ac7dc56d49` | loads a scenario for free play: tells it (`140d41900`), and makes its bots | called by `1411f0d70` | `Arena::open` | whole |
| `1411df0b0` | `56b05fcf2717` | changes the way of playing: takes the bots away, gives the player a new life, and lets the map be built anew | called by `1411f6170` | `Arena::leave_free_play` | whole |
| `1410a7cd0` | `db74c994a72d` | takes all bots away, one after the other | calls `141034ee0` in a loop | `Arena::leave_free_play` | whole |
| `14109f700` | `8cd18a62d6a3` | builds the map anew as the way of playing changes, always with a score | the state of the game signs it up in `14109eef0` | `Arena::leave_free_play` | whole |
| `14109f840` | `4e736a0055f0` | builds the map for free play if it or its scale is another one | called by `14109f700` | - | whole |
| `1409d8490` | `14554449e018` | clears both parts of the map | called by `14109fc50` | `Arena::lay_map` | whole for a run of a scenario, which needs: the order |
| `1409d8190` | `e6039a6b7ff0` | begins the end of all objects of the map, in the order of their list. Their steps go on until the engine collects garbage | reached through slot +0x5d8 of the map (`141113200`) | `Recorders::lay` | whole for a run of a scenario, which needs: that the steps stay |
| `141040b40` | `9d791ffe0201` | makes the weapon that only an ability shoots, right after that ability | calls `141096790` | `Recorders::renew` | whole |
| `1411f27f0` | `5814081a1541` | loads the last scenario when the level is open, or only the map of one that was chosen before | called by `1411e8be0` | `Arena::open` | whole for a run of a scenario, which needs: the order |
| `141063610` | `d541112599b8` | brakes a character that is too fast | called by `141402960` | `rein`, `reined` | whole |
| `141075300` | `21d5d2472c47` | tick of a character | has the string "MetaCharacter.Tick" | `Arena::act`, `Figure::act` | whole |
| `14106de40` | `5cd940fd609d` | jump key of a recording or of the controller | only in a table of functions | `Figure::leap` | whole |
| `1410643f0` | `44267f69c3a3` | keys that are wanted become held, 1 | - | `Figure::match_keys` | whole |
| `141064420` | `cddbc28cc594` | keys that are wanted become held, 2 | - | `Figure::match_keys` | whole |
| `141049980` | `4e4de3952f79` | whether a recording with `OverrideMovement` plays that puts the character to its places | called by `1410421c0`, `141045bf0` | `Deck::leads` | whole |
| `14106e850` | `9e083c501bf2` | whether something keeps a character from turning | - | `Hands::press` | whole |
| `141041090` | `4ee20143489b` | collects pushes for the next step | called by `141063300`, `141063480` | `Figure::push` | whole |
| `1410410f0` | `eb4d6d0dadd7` | uses these pushes, and lets a character leave the ground | only in a table of functions | `Climb::heave` | whole |
| `142b2dc20` | `fd97c6069ae2` | adds a steady force such as that of the jetpack, and lets a character leave the ground that is stronger than gravity, of the engine | called by `1410410f0` | `Climb::heave` | whole |
| `1410422a0` | `7a27767b91b2` | clears the pushes that wait and the sum of those that did not lift the character, after each step and as a new life begins | movement table +0x728, called by `142b3c470` and `141070d10` | `Figure::forget_pushes`, `Climb::heave` | whole |
| `142b2d290` | `6a85d24d9675` | adds a push divided by the mass, of the engine | only in a table of functions | `Figure::push` | whole |
| `14106f620` | `31cc98ac2f8c` | gives a character another speed, or adds one to `141042b60` | only in a table of functions; called with a speed in place of its own by all dashes and jump pads | `Figure::throw`, `Figure::jump`, `Figure::rise_up` | whole |
| `142b3a260` | `e544cee9693d` | keeps that speed for the next step, of the engine | only in a table of functions | `Figure::throw` | whole |
| `142b3c470` | `9a719838026c` | order inside one step of a movement, of the engine | only in a table of functions | `Figure::be_urged` | whole for a run of a scenario, which needs: the order of the calls |
| `142b3a720` | `265f636f198d` | moves somebody with the moving body below, of the engine | movement table +0x610, of the engine | - | whole, nobody stays on another one (0x142aedc30) |
| `142b4e460` | `d9fee0db0514` | crouching of the engine before a movement | movement table +0x730, of the engine | - | whole, nothing in the game or its Blueprints asks for it (bit 0x10 at +0x38c) |
| `142b4e410` | `c38545cb9162` | crouching of the engine after a movement | movement table +0x738, of the engine | - | whole, nothing in the game or its Blueprints asks for it (bit 0x10 at +0x38c) |
| `142b40490` | `ea503d282f32` | turns a body to its movement or its controller, of the engine | movement table +0x7e0, of the engine | - | whole for a run of a scenario. The start, it does nothing because 0x142b2c560 and the Blueprint leave both of its bits off (+0x1f0) |
| `142aefd90` | `05b688f217a9` | lets go of the jump key of the engine after a movement | character table +0x848, of the engine | - | whole, nothing that sets its bit was found (4 at +0x330) |
| `141065ef0` | `63eb2028cd7c` | height while crouching | only in a table of functions | `Stance` | whole |

#### Hits, health, deaths and new lives

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `14106bbf0` | `73d1872436d0` | damage of a character | called by `14103f120`, `14106fa10` | `Arena::strike` | whole |
| `14106cdb0` | `03cde7549cc8` | gives a character a share of some damage as health | only a Blueprint can call it (`HandleLifesteal`), and none that was unpacked does | - | whole |
| `14106fa10` | `9b3b85c8a262` | damage of weapons, projectiles, abilities and zones (`MetaTakeDamage`), unless the character is protected or the run is over | only in a table of functions | `Arena::hurt` | whole. A mark for that which only free play sets (`1410700a0`) is left out |
| `141074e30` | `231e9f985717` | the same for others that ask first | - | `Arena::hurt` | whole |
| `1410703a0` | `682be01aa27f` | a step of the health that comes back | called by `141070d60` | `Health::step` | whole |
| `141070d60` | `0378edc2e028` | starts these steps | called by `14106bbf0`, `1410717e0` | `Health::rise` | whole |
| `141072000` | `68498cc3b727` | sets the health | called by `141065350`, `14106c3d0` | `Health` | whole |
| `141064560` | `d25336d1ab2e` | protects a character after a respawn | called by `141064600`, `14107f440` | `Health::protect` | whole |
| `141063480` | `3cf73350859f` | push by damage | called by `14106c3d0`, `14106bbf0` | `Arena::push` | whole |
| `141070410` | `a25e9f852678` | health for a kill | only in a table of functions | `Arena::credit` | whole |
| `1411eba20` | `b1178aa3e1d2` | takes all projectiles away, as a run ends or is made ready | called by `1411ec590`, `1411f2d90` and others | `Arena::end_darts` | whole for a run of a scenario, which needs: the projectiles |
| `141293120` | `0cf0470a17a2` | takes the score at once, as a run ends | on the event +0x120, through `141294860` | `Arena::end_run` | whole for a run of a scenario, which needs: when it does |
| `1411f2030` | `b2e1ddff2185` | ends a run after enough kills | - | `Arena::fall` | whole |
| `1411f1fb0` | `4529b5815dec` | ends a run after enough damage | called by `14106bbf0` | `Arena::strike` | whole |
| `1411f1e60` | `2446623a52fb` | ends a run when the player has no life left or no bot is left | called by `141065350` | `Arena::end` | whole |
| `141065350` | `2fa92fd45d76` | death of a character | called by `14106bbf0` | `Arena::die` | whole |
| `141064120` | `61c812ae655d` | waits for a group | called by `141065350` | `Arena::wait` | whole |
| `141073330` | `ad274d33b486` | starts the time until a respawn | called by `141064120`, `141065350` | `Arena::wait_for` | whole |
| `14106f300` | `ab18da8fefe7` | respawn after that time, again each 0.02 s until there is room | - | `Lives::retry`, `Arena::show` | whole |
| `141070a60` | `8fc9f967a545` | respawn of a character | called by `141073330` | `Arena::respawn`, `Figure::renew` | whole |
| `1411f7620` | `429191861155` | waits for the start of the run before the recording at a respawn | called by `141470010` | `Lives::play` | whole |
| `1411f7590` | `b8c0bd9caed2` | whether that has come, in the next frame | only in a table of functions | `Lives::play` | whole |
| `141070d10` | `dbc5bddad193` | way of moving after a respawn | only in a table of functions | `Figure::renew`, `Figure::begin_to_walk` | whole |
| `142b02230` | `aa11f4322d82` | the same of the engine | called by `141070d10` | `Figure::renew` | whole |
| `142b46160` | `d37b0d7505f5` | way of moving at the start, of the engine | called by `1410458c0` | `Figure::land`, `Figure::begin_to_walk` | whole |
| `141073910` | `af06e2fb028e` | what is new after a respawn | called by `141070a60` | `Figure::renew`, `Arena::respawn` | whole, but not what it does outside of a run |
| `14106f7a0` | `d80e819a0490` | makes a character another bot | called by `14102ad60`, `141034450` | `Figure::turn_into` | whole |
| `1410717e0` | `74195cd29632` | puts the settings of a profile into a character | called by `14106f7a0` | `Figure::turn_into` | whole for a run of a scenario, which needs: only the settings that the simulation has, and the pause of its health (`Health::turn_into`) |

#### Keys of the player

The events of the Blueprint `NewCharacterPlayerController` call these functions. They ask the class of the run whether an axis or a key is constrained (`IsPlayerJumpConstrained` and others), which only its mode for experiments
does, not a scenario.

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141137c60` | `2d8584546972` | key ahead, unless the character is hidden | native `MoveForward` | `Hands::press` | whole |
| `141137cd0` | `2d8584546972` | key to the side, unless the character is hidden | native `MoveRight` | `Hands::press` | whole |
| `14113ab20` | `8901573858ba` | turns the view, unless the character is hidden | native `Turn` | `Hands::press` | whole |
| `141137230` | `0515f51bab4a` | jump key, unless the character is hidden, and an early respawn | native `JumpPress` | `Hands::touch`, `Arena::return_by_hand` | whole |
| `141134d70` | `4142e00637bd` | crouch key, also for a hidden character | native `CrouchPress` | `Hands::touch` | whole |
| `141139150` | `1e524a9f3c53` | key for shooting, and an early respawn | native `ShootPressed` | `Arena::hear`, `Arena::return_by_hand` | whole |

#### Places

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141064600` | `a45c55b0c5cb` | puts a character on a place | called by `141070a60` | `Arena::place` | whole |
| `14111ce50` | `b8c835a21387` | keeps a part of a volume | called by `14111b520` | `Cells::reach` | whole |
| `1410391e0` | `5dc6aeaac809` | keys for the distance to the target | called by `141038ae0` | `pilot.json`: `leave_keys`, `follow_keys` | whole |
| `141068ac0` | `08c1b48de642` | chooses a place | called by `141064600` | `Search::choose`, `Arena::find_place` | whole |
| `14111a7a0` | `85828645df7b` | whether a spawn point can be used | only in a table of functions | `Watch::allows` | whole |
| `1410a2c20` | `1bc437187561` | angle between two others | called by `141027450`, `14102ec30` | `places.rs`: `gap` | whole |
| `14111ab10` | `707692ae4c19` | whether a place is for a team | called by `141110c60` | `Place::is_for`, `Slot::mask` | whole |
| `14111a660` | `41a73be78e84` | makes a spawn point, whose mask of teams is 0 and whose weight is 1 | constructor of `MapCreatorSpawnPoint` | `Place` | whole |
| `14106ce30` | `86bf27a3d606` | gives a character a place as soon as the map is there | calls `141070a60` | `Arena::settle_in` | whole |
| `14106bb50` | `be128bd20985` | gives the player a place as a run with a score begins | calls `141070a60` | `Arena::begin` | whole |
| `142c918a0` | `0cf6d7be29be` | looks for the `PlayerStart` of the player | slot +0x788 of the mode of the game | `arena_lives.start` | whole |
| `142c91990` | `3be3f8100a97` | makes his character at that start | slot +0x790 of the mode of the game | `arena_lives.start` | whole for a run of a scenario. Its place, not how it finds the character |
| `1411f0d70` | `b5d0af50e5ab` | loads a scenario, and opens the level only if another one is open | compares the name of the level | - | whole for a run of a scenario, which needs: what it does with the level |
| `1411eb010` | `71279ec5b48e` | loads a scenario into the open level | called by `1411f0d70` | - | whole |
| `14111aa10` | `c39e8c1466fb` | whether a place is for a character | called by `141110c60` | `Place::is_for` | whole |
| `141110c60` | `0a6fb20bbcec` | which teams a place is for | called by `141068ac0` | `Slot::mask` | whole |
| `14111be00` | `cde4024b321d` | which parts of a spawn volume can be used | only in a table of functions | `Cells` | whole |
| `14111b520` | `4e3bc1c68e7a` | halves a part of a volume | called by `14111be00` | `Cells::keep` | whole |
| `14111d0a0` | `e5a69c263afc` | splits a part along each axis | called by `14111b520` | `Cells::split` | whole |
| `14111b240` | `a728eb164a6f` | keeps the parts outside of all balls | only in a table of functions | `Cells::avoid` | whole |
| `14111cc90` | `254d44d064fc` | compares a part with a ball | only in a table of functions | `Cell::in_ball` | whole |
| `14111d4d0` | `96c50ed084c0` | compares a part with the view of the player | only in a table of functions | `Cell::before` | whole |
| `14111b910` | `972915d22545` | draws a part | called by `14111be00` | `Cells::draw` | whole |
| `14111bc80` | `a49e560f290b` | draws a point in it | called by `14111be00` | `Cells::draw` | whole |
| `141110030` | `f774483c1368` | lowest corner of all blocks | - | `map/read.rs` | whole |
| `1411129d0` | `e3b726f938f2` | puts what kills below the map | only in a table of functions | `Object::pit` | whole |
| `1410367b0` | `f8b22a9e6284` | waypoints of a place | called by `141064600` | `common/waypoints.rs`, `Pilot::take_path` | whole |
| `141074f00` | `ae35cfda0534` | a teleporter takes a character | - | `Arena::lead_away` | whole |
| `1410752b0` | `3cea249caaa1` | teleports it | called by `141074f00` | `Arena::teleport` | whole |
| `142a0c050` | `4f1b6e9ac8d0` | puts a body somewhere, of the engine | only in a table of functions | `Arena::teleport` | whole |
| `142e89a50` | `20ae69bebc5f` | tells the movement of a character about that, of the engine | only in a table of functions | `Figure::jump_to` | whole |
| `142b3be40` | `c336d4a7eb10` | whether it still walks there, of the engine | movement table +0x518 | `Walker::jump`, `Figure::stands_at` | whole |
| `142b031b0` | `a05c7554d7c2` | a character gets another floor, and jumps off at once if that is a character, of the engine | only in a table of functions | `Walker::jump_off` | whole |
| `142aedc30` | `4f03cb910716` | whether it can stand there, of the engine | only in a table of functions | `Walker::jump_off` | whole |
| `142e76900` | `5559bc5e655e` | whether a body lets others stand on it, of the engine | only in a table of functions | `Walker::jump_off` | whole |
| `142b39f20` | `34a53356b834` | jumps off, of the engine | movement table +0x668 | `Leaper::leave` | whole |
| `142b37a70` | `a91943618091` | in which direction, of the engine | movement table +0x670 | `Leaper::leave` | whole |
| `142b387f0` | `671a11dd6f8d` | a random angle, of the engine | movement table +0x968 | `Leaper::leave` | whole |
| `142b37fb0` | `826d4b1eca50` | which speed of its floor somebody takes along, of the engine | movement table +0x660 | `Leaper::leave` | whole. After a recording it is 0 |
| `142b4e570` | `9904fed6379d` | looks for the floor there, of the engine | movement table +0x9e8 | `Walker::jump` | whole |
| `142d45350` | `5513e188ebf8` | looks for a free spot, of the engine | called by `142a0c050` | `spots.rs`, `Figure::free_step` | whole |
| `142d431e0` | `55dc8f0a7c3d` | the steps of that | called by `142d45350` | `spots.rs`, `pushes::put` | whole |
| `142d40e60` | `77ece355d0c8` | how far a body has to go out of another one | called by `142d431e0` | `spots.rs` | whole |
| `142d40ad0` | `3ce424b0d14a` | whether a body, made smaller by 0.15 cm, reaches into something there, which all tries after the first one ask, of the engine | called by `142d431e0` | `Obstacles::squeeze` | whole. It only answers yes or no, which is what the other one answers too |

#### Bodies

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141060dd0` | `da68dc2cf35d` | body of a pillar | called by `141073510` | `Shells::size_up`, `Trim` | whole |
| `141061940` | `86fc863918c4` | body of a box | called by `141073510` | `Shells::size_up`, `Piece::block` | whole |
| `141060350` | `8a1519aca093` | body of a ball | called by `141073510` | `Shells::size_up`, `Trim` | whole |
| `14104ea50` | `1aabdbeac4de` | makes the parts that things touch | called by `14104d0d0`, `14104d4b0` | `Build::limbs` | whole |

#### Hits on the model of a character

`MeshHitDetection` (C-110). The model component is at +0x280 of a character. Its table of functions is at `1443f9508`.

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141071190` | `a312e39de34e` | gives the shapes or the model their collision | reads +0x800, called by `1410717e0` | `Being::seen`, `skins::model` | whole. `1410512e0`, which it calls first, only shows and hides parts and their outlines |
| `142b607a0` | `4d1bc005c1fb` | ends a touch on both sides, of the engine | called by `142b7b730` | `Swings::touch` | whole |
| `142b96a80` | `2c0b4ee6daf3` | moves the bones of a model, of the engine | - | `Arena::animate` | whole |
| `142b958a0` | `9f4b4bfc30a3` | makes a pose, or takes the one of the files, of the engine | called by `142b95510` | `skins::rest` | whole |
| `142b8b8c0` | `89872ae877bf` | lets another thread make a pose, of the engine | called by `142b96a80` | `Arena::animate` | whole for a run of a scenario, which needs: only what waits for what |
| `14104b5b0` | `91c310a44550` | gives a character the model with a name, or does nothing if there is none | native `ApplyCharacterModel` | `skins::model`, `Skin::dress` | whole |
| `1413bb210` | `a37d2fa365f9` | the bone that is the head for projectiles (`GetHeadShotBoneName`, +0xa88) | called by `14106e330`, `141075410` | `Figure::pads` | whole. Only a model with bones sets it |
| `14104bc80` | `48963114c77f` | all packs with models | called by `14104b5b0` | `skins::model` | whole |
| `141012a20` | `4c8e443de316` | whether the player owns the Anime pack | native `UserOwnsAnimeDLC` | - | whole |
| `141068790` | `bbee5d19224a` | which model a character gets | returns the name at +0x7e0 | `skins::model`, `skins::corpse` | whole for a run of a scenario. The settings of the player that replace a model are missing |
| `141051840` | `1ccc1ab622e0` | gives all characters their models anew | calls `141068790` and `14104b5b0` for each | `skins::corpse` | whole for a run of a scenario, which needs: what it switches for a body after a death |
| `1413b7e90` | `191c6ff60356` | makes a model with bones: without a name, and it allows a body after a death | sets +0x28 to 0 and +0xa9 to 1 | `skins::corpse` | whole for a run of a scenario, which needs: these two |
| `142d17330` | `c701059f39ac` | makes a name out of a text for a Blueprint, of the engine | native `Conv_StringToName` | `skins::named` | whole |
| `1415d0e00` | `7ccc2510af56` | makes a name out of a text, of the engine | an empty text gives 0 | `skins::named` | whole for a run of a scenario, which needs: the empty text |
| `141402070` | `0296b14be8e6` | lets the Blueprint put on the model (`SetCharMesh`) | called by `1410717e0` | `Skin::strip`, `Shells::lay`, `Skin::dress` | whole |
| `141070510` | `888a516dfd6c` | gives all shapes of `MainBB` the meshes of the usual model again (`ResetAllBBComponents`) | called by `SetCharMesh` of the Blueprint | `Shells::lay` | whole |
| `141050fa0` | `21f0a1c6568b` | does that for each of the 8 shapes | called by `141070510` | `Shells::lay` | whole |
| `142b97cc0` | `a28e309e007d` | puts a piece into the middle without a turn and with the scale 1, of the engine | called by `141050fa0` | `Shells::lay` | whole |
| `142bc4a10` | `2c1799b786ea` | gives a piece another mesh and with that a new body, or does nothing if it is the same (`SetStaticMesh`), of the engine | called by `141050fa0` and `ApplyMeshes` of the Blueprint | `Shells::lay` | whole |
| `14104dad0` | `bbcf3ce180b4` | all 16 shapes of `MainBB` and `ProjBB` | called by `141071190` | `Shells::renew` | whole |
| `14104d970` | `3305c3ec9a39` | those of them that count, or none with `MeshHitDetection` | called by `141071190` | `Shells::limbs` | whole |
| `141050cb0` | `4eaf91be04b7` | puts another mesh on a character, which begins its pose anew | called by `DefaultSkeletalCharacterModelBP` | `Skin::strip`, `Skin::dress` | whole for a run of a scenario. The materials are missing |
| `1410705b0` | `0b4392fac087` | forgets the parts of the last model (`ResetCharacterModel`), but not its mesh | called by `SetCharMesh`, table of the character for models at `143de78d8` +0x198 | `Skin::dress` | whole |
| `14106f0f0` | `67f0369604f6` | the height and the radius for the scale of a model | slot 0x100 of the table at `143de78d8` | `skins::model` | whole |
| `141075410` | `359c721efc1d` | whether the crosshair of the player is on somebody, and on a head | compares the bone with the name that the model gives | - | whole. It only tells `ColorManager`, which mixes the colours of the shapes from that (`141055780`, `141055210`) |
| `14106b440` | `1f6bbfc7acb1` | leaves a body behind that falls | called by `141065350`. Its Blueprint events are `GibDummyBP` and `GibDummyBoneBP` | `Arena::leave_corpse`, `Recorders::fall` | whole. The first settings of the game (`HideGibs` in `DefaultUserSettings.json`) hide all bodies, so nobody leaves one. It shows something and takes places in the queue: the body has physics, but nothing that looks for shapes finds it (`SetCollisionEnabled(2)`), and it lets players through |
| `1410361e0` | `83a2398b6874` | signs a controller up for the places of its new body, +0x578 | slot +0x6a8 of the controller | `Recorders::wake` | whole for a run of a scenario, which needs: the call of `14102f7a0` |
| `142b781d0` | `011c3a2a6d43` | gives a movement what it moves, or takes that away, of the engine | slot +0x458 of a movement | `Recorders::land` | whole for a run of a scenario, which needs: that it ends the step then |
| `142b11ee0` | `ae07f76f23cd` | begins a part, which gives it a step, of the engine | called by `1430417a0` | `Recorders::play` | whole for a run of a scenario, which needs: the step |
| `1410745b0` | `fc61981afa27` | shows a number over a character that is hurt, if the settings want that | reads `FloatingCombatText` and +0x1db | - | whole for a run of a scenario, which needs: the settings |
| `141088900` | `1f6404be1b0e` | leaves a mark on a wall, if `DecalTime` is above 0 | names "KovDecal" | - | whole for a run of a scenario, which needs: the setting |
| `14135a5f0` | `c29fe5fe5350` | the first values of the settings that are numbers | called by `14103c0e0` | - | whole for a run of a scenario. That `DecalTime` is not in it, so it is 0 |
| `14135a9c0` | `d1b115696f58` | the first values of the settings that are switches, which is an empty list | called by `141023770` | - | whole |
| `1410959a0` | `61f0eb80ee75` | whether a player sees the weapon in his hands while he looks through its sights (`ShouldOverrideHideWeapon`) | called by `141080710` | - | whole. It only shows something |
| `141080710` | `1213fa1dfccd` | the crosshair and the weapon that a player sees | calls the event `UpdateThirdPersonWeaponModel` (`141471900`) | `Being::grasp`, `Dancer::take` | whole for a run of a scenario. The looks of weapons are missing |
| `14105d270` | `8cd91857a7e3` | makes a character: the camera in its eyes hangs on what sways after a landing, and the one behind it on that | has the string "CameraViewbobShifter" | `Shells::new`, `Shells::flesh`, `Being::brow`, `Being::lift`, `trunks` | whole for a run of a scenario, which needs: the pieces, where they hang and their first sizes |
| `142e93a10` | `e1daac6c490f` | a capsule with a scale, of the engine | called by `142e99a00` | `Pad::size`, `Pad::on` | whole |
| `142eb99f0` | `486dd9d40c06` | lets all bodies follow the bones, of the engine | called by `142b95d60`, `142f8efe0` | `Skin::hang` | whole for a run of a scenario. The switches that no character uses are missing |
| `142e9ea40` | `44d48d6786fd` | the loop of that, of the engine | called by `142eb99f0` | `Skin::hang` | whole |
| `142f8efe0` | `1f97bf7e726f` | the model has moved with its character, of the engine | only in a table of functions | `Being::hang` | whole |
| `142b95d60` | `e00df3f13173` | a new pose is there, of the engine | called by `142b88b40` | `Arena::animate` | whole |
| `142aff4a0` | `3d043fe0bb16` | lets the model wait for the movement of its character, of the engine | writes the component at +0x288 | `Arena::animate` | whole for a run of a scenario, which needs: only the order |
| `142bc6630` | `21950d7cc84a` | whether the model was drawn a short time ago, of the engine | reads +0x284 and the time of the world | `Skin::is_fresh` | whole |
| `142bc5bf0` | `658f4b55e549` | whether the bones move in this frame, of the engine | only in a table of functions | `Skin::is_fresh` | whole |
| `142b9c530` | `f3313f878013` | the same for a mesh with bones, of the engine | table of the mesh +0x930, calls `142bc5bf0` | `Skin::is_fresh` | whole. It does not ask whether the character is hidden |
| `142b9c470` | `3df56fb5e23f` | whether the animation of such a mesh goes on, of the engine | table of the mesh +0x938 | `Skin::dance` | whole. It does not ask that either. With `bPauseAnims` (+0x8c1, 0x40), nothing goes on |
| `142b9e430` | `01a7b270c522` | lets that animation go on, of the engine | table of the mesh +0x908, calls `142b9cdd0` | `Skin::dance` | whole for a run of a scenario. The ways to leave out frames, which no character uses, are missing |
| `141e51590` | `d0dd9a9d7bcc` | tells a component when it was drawn, of the engine | writes +0x284 and +0x288 of the component at +0x110 | `Arena::draw` | whole |
| `141ee6c40` | `3b5452568310` | sorts what is in the picture, of the engine | calls `141e51590` with 1 | `Arena::draw` | whole for a run of a scenario, which needs: only when it counts as drawn |
| `141f14fa0` | `1ee911fda680` | adds something to a shadow, of the engine | calls `141e51590` with 0 | - | in part: with the first settings of the game, there are no shadows (`Shadows` 0) |
| `141f15640` | `491020aafba4` | the same for lights that move, of the engine | "r.Mobile.EnableStaticAndCSMShadowReceivers" | - | the same |
| `141ee1450` | `02a897067993` | what is within the sides of the picture, of the engine | one of eight versions, called through `141ee59f0` | `Sight::shows` | whole for a run of a scenario. The limits for distances are missing |
| `142be1ac0` | `e14d573c535d` | whether a ball reaches into the picture, of the engine | called by `141ee1450` | `Sight::shows` | whole |
| `142be1800` | `0f37ef836588` | whether a box does, of the engine | called by `141ee1450` | `Sight::shows` | whole |
| `142ba9240` | `64a47adb7ddc` | the frame around a model, of the engine | called by `142b86f00` | `Skin::measure` | whole for models without another one that leads them |
| `142b9c330` | `2eab15f1889d` | whether a part can be seen in the game, of the engine | called by `142ba9240`, asks its owner (+0x58) and the marks +0x14c and +0x14d | `Being::hides_mesh` | whole |
| `142ea3960` | `4c372cbfa0b5` | the frame around the capsules, of the engine | called by `142ba9240` | `Skin::span` | whole |
| `142b141a0` | `36a07ff1cecf` | the box around the shapes of a body, of the engine | called by `142ea3960` | `Pad::corners` | whole for a run of a scenario, which needs: the part for capsules, and the scale |
| `141546de0` | `2239774525a0` | a box and a ball as they are after a change of place, turn and scale, of the engine | called by `142b86f00` | `Frame::led` | whole |
| `141546f10` | `466f82be059e` | the same with a turn as four numbers, of the engine | called by `142ba9240` | `Spot::frame` | whole for a run of a scenario, which needs: only its result |
| `142be00b0` | `e64e212c6824` | the sides of what a camera sees, of the engine | called by `142f68ff0` and `142be0860` | `Sight::shows` | whole |
| `142f68ff0` | `615db689952f` | chooses these sides, of the engine | calls `142be00b0` | `Sight::shows` | whole |
| `142f069c0` | `ff8e32e9e017` | whether a camera is to see something, of the engine | asks for the owner of the view (+0x240) | `Arena::draw` | whole for a run of a scenario, which needs: the part for owners |
| `142f06800` | `39781c439768` | whether something casts a shadow for a camera, of the engine | the same | `Arena::draw` | the part for owners |
| `14106fce0` | `d919ba13f887` | hides the meshes of a character from its owner, or shows them | called by `141071380`, takes the list +0xaa0 (`14106f1b0`) | `Arena::draw` | whole |
| `142b9b0d0` | `88348c816045` | hides a component, of the engine (`SetHiddenInGame`) | slot +0x468 of the table then only draws anew | `Being::worn` | whole |
| `142b54110` | `6f9455502a51` | what every visible component has at first, of the engine | sets the scale of the frames +0x27c | - | whole for a run of a scenario, which needs: only the flags for shadows |
| `141e304d0` | `d83f3a8d7c64` | puts components into the scene of the renderer, of the engine | called before each picture | - | only which frames get a padding: those for what is hidden |
| `141ef7760` | `08801d781b52` | what is hidden behind something, of the engine | calls `141ec1bb0` | - | needs the graphics card |
| `142ae8470` | `223df44cf764` | what a character has at first, of the engine | called by `14105d270` | `Skin::dance`, `recorders.rs`: `MADE` | whole for a run of a scenario. The setting for ticks without a picture, and the order of its parts |
| `142eabd70` | `32c1d575002c` | looks for what the model touches after a new pose, of the engine | called by `142b95d60` | `Arena::animate` | whole |
| `142f805d0` | `4e0453533314` | what any body of a model touches, of the engine | slot 0x558 of the table | `Object::is_new` | whole |
| `142b578e0` | `941512466d3e` | two components begin to touch each other, of the engine | has `142b691c0` in it | `Swings::touch`, `Object::begin` | whole for the balls of abilities; objects of maps do not find a model as a whole. After its lists, it tells the components, and then the characters only if no other parts of them touched before (`142a005a0`) |
| `142a005a0` | `5e32d0a97338` | whether two things touch each other with any of their parts, of the engine | called by `142b578e0` | `Object::begin`: `feels_once` | whole |
| `142b513b0` | `09eac64bd3b6` | whether they already touched, which counts each body of a model on its own, of the engine | called by `142b578e0` | `Swings::touch` | whole |
| `142f8ee00` | `667bfb0b9045` | lets all bodies know whether the character can be touched, of the engine | called by `142f07560` | `Being::hang` | whole |

#### Poses of models

How the bones of a model get their places (C-111). Only the functions that the characters of the game need.

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `140f2adc0` | `e2600710609b` | puts bones together that hang on each other, of the engine | one bone after another by the list of parents | `poses::whole` | the way for scales below 0 is missing |
| `142a4e730` | `25cf0f2375f5` | moves a pose to another one, of the engine | - | `mixing::lean` | whole |
| `142a17270` | `70d72383aeef` | mixes several poses, of the engine | calls `1402970a0`, then `140296ff0` for each other one | `mixing::mix` | whole for a run of a scenario. The curves are missing |
| `1402970a0` | `9826f0bec087` | the first pose times its weight | called by `142a17270` | `mixing::mix` | whole |
| `140296ff0` | `9826f0bec087` | adds a pose times its weight | called by `142a17270` | `mixing::mix` | whole |
| `1402950e0` | `1fa8f033dd72` | one bone of that | called by `140296ff0` | `mixing::mix` | whole |
| `142a13f20` | `46ade74f934f` | adds a pose that only says what changes, of the engine | calls `142a13ff0` | `mixing::add` | whole for a run of a scenario. The one seen from the model is missing |
| `142a13ff0` | `b6d29f6ab987` | the bones of that | called by `142a13f20` | `mixing::add` | whole |
| `140295340` | `f1d9f7e52ef4` | one bone of that | called by `142a13ff0` | `mixing::add` | whole |
| `142a9eb30` | `ed66ff710b63` | gives all turns their length back, of the engine | called after each mix | `mixing::tidy` | whole |
| `1404d5f20` | `3560a35d97c7` | one turn of that | - | `mixing::unit` | whole |
| `142a149f0` | `7de250cb59d8` | the shapes of soft changes, of the engine | a switch with 15 cases | `Easing::at` | whole for a run of a scenario. The case with a curve is not built |
| `142a29220` | `eb5dfa3cc136` | lets a soft change go on, of the engine | called by `142a65530`, `142a64e00` | `Fade::step` | whole |
| `142a27b50` | `202bf3fa8834` | gives a soft change its length, of the engine | - | `Fade::new` | whole |
| `142a28f00` | `836ae4b360ef` | gives a soft change its ends, of the engine | - | `Fade::new` | whole |
| `142a25160` | `f0067f6e1716` | whether a soft change is over, of the engine | - | `Fade::is_over` | whole |
| `14268c960` | `0562de2aa629` | lets the poses of a list come and go, of the engine | calls `142a50960`, `142a29220` | `Choice::step`, `Choice::turn_to` | whole for the models of the game, but for the gun list of `Anime Girl` in `Idle`, which begins its sequences anew (+0x32). That is missing, and not visible: each of these has a single key |
| `142668020` | `efe1c79cbe1d` | the pose of a list, of the engine | calls `142a173e0` | `Choice::mix` | whole |
| `142a173e0` | `39115348fa9d` | mixes several poses for that, of the engine | called by `142668020` | `Choice::mix` | whole for a run of a scenario. The weights for each bone are missing |
| `142a65530` | `59ee2968dda9` | the states of a model in a frame, of the engine | calls `142a50b40`, `142a63b10` | `Machine::step` | whole for the models of the game |
| `142a50b40` | `3186e653a9af` | which way out of a state is open, of the engine | called by `142a65530` | `Machine::step` | whole for a run of a scenario. States that only lead on are missing |
| `142a54b90` | `f4cfd11c3288` | how much of the pose comes from a state, of the engine | - | `Machine::weight` | whole |
| `142a63b10` | `258a6c53d41a` | lets a change of the state go on, of the engine | called by `142a65530` | `Change::step` | whole. The game counts with 32 bits, which decides about the last frame |
| `142a506c0` | `fcf94eb04ddf` | the pose of all states together, of the engine | calls `142a4e490` | `Machine::mix` | whole |
| `142a4e490` | `46d2bf809813` | the pose of one change, of the engine | called by `142a506c0` | `Machine::mix` | whole for a run of a scenario. The weights for each bone are missing |
| `142a6f660` | `320c64471577` | GetAnimationPose: the pose of a sequence, of the engine | table of sequences at `1443cb948` +0x2c8 | `Sequence::pose` | whole for a run of a scenario. Without the keys that only the editor of the engine has |
| `142a6ffa0` | `d2f7f0d5fdfa` | GetBonePose: sets the pose before a sequence is unpacked into it, of the engine | "AnimSeq_GetBonePose" | `Sequence::pose` | whole for a run of a scenario. Without curves and notes |
| `142a300d0` | `bf8b2f2fe422` | unpacks all bones of a sequence and adapts their places, of the engine | "ExtractPoseFromAnimData" | `Sequence::bone`, `Skeleton::read` | whole, but three ways to adapt places and the root motion are not built, because no file asks for them |
| `142a26d80` | `632ff0548df0` | adapts the place of the first bone, of the engine | called by `142a300d0` | `Sequence::bone` | whole for a run of a scenario, which needs: the same |
| `142a35210` | `b31f45d1c954` | the turn of a bone at some second, of the engine | "%i: unknown or unsupported animation compression format" | `archive::sequences`, `Keys::around` | whole, but two formats that no file has are not built |
| `142a3a230` | `516303729b44` | the place of a bone at some second, of the engine | the same text | `archive::sequences`, `Keys::around` | whole |
| `142a37bf0` | `c5feae2b5c95` | the scale of a bone at some second, of the engine | the same text | `archive::sequences`, `Keys::around` | whole |
| `142a2f850` | `9dc2703ee925` | all three of one bone, of the engine | calls `142a35210`, `142a3a230`, `142a37bf0` | `Sequence::pose` | whole |
| `142a1ce30` | `3875ddc4cc24` | all three of all bones, of the engine | table of `142a2f850`, the place before it | `Sequence::pose` | whole |
| `1403389f0` | `099ea0b94b66` | the turns of all bones on a processor with AVX2, of the engine | called by `14041fb70` | `archive::sequences` | compared, not read |
| `140340ba0` | `e51c098ea557` | the places of all bones on such a processor, of the engine | called by `14041fea0` | `archive::sequences` | compared, not read |
| `140348570` | `50f2f8304a0f` | the scales of all bones on such a processor, of the engine | called by `14041fcf0` | `archive::sequences` | compared, not read |
| `142a810e0` | `30979ee8e3f9` | what a blend space has before its file is read, of the engine | sets 100 and 4 three times | `archive::animations::axis` | whole for a run of a scenario, which needs: the axes |
| `142a97350` | `1a774f2553ac` | where a value is on an axis of a blend space, of the engine | - | `Axis::at` | whole |
| `142a96940` | `935b5518284e` | one corner of the grid, of the engine | called by `142a9a6f0` | `Space::around` | whole |
| `142a9ad20` | `227dd08b4c64` | which sequences of a blend space count, of the engine | - | `Player::choose` | whole |
| `142aa8640` | `3228c550ecf5` | lets a blend space go on, of the engine | 27,660 characters | `Player::step` | whole for the models of the game, whose files have no smooth inputs or weights and no groups. In a frame of up to 0.0001 s, the inputs stay as they are (`142a52ed0`) |
| `142a936d0` | `a91f9bda2ba8` | the length that the sequences give together, of the engine | called by `142aa8640` | `Player::length` | whole |
| `142a147c0` | `b41b3a446dec` | lets the second of a sequence go on, of the engine | called by `142aa8640` | `spaces::onward` | whole |
| `142a939b0` | `fe89f4f0abc0` | the pose of a blend space, of the engine | - | `Player::mix` | whole |
| `14263f400` | `2e9a9c8b2b2f` | bends two bones so that the third one reaches a place, of the engine | calls `14263fb80`, `14154ecc0` | `limbs::bend` | whole |
| `14263fa90` | `1bb30b98f30b` | the same without a list of bones | called by `1426668f0`, calls `14263f400` | `limbs::bend` | whole |
| `14263fb80` | `ce3e8ce92c3a` | the places of the bones of that | called by `14263f400` | `limbs::solve` | whole |
| `142658690` | `1a4578cc6598` | the node that bends an arm, of the engine | calls `1426668f0`, `14267eb30` | `Reach::bend` | whole |
| `1426668f0` | `70690054739a` | where the arm of that node goes, of the engine | calls `14263fa90` | `Reach::bend` | whole for a run of a scenario. The turn of the hand and the limits for twists are not built |
| `142645b10` | `a1c611679286` | a place that is seen from a bone, of the engine | called by `1426765c0` | `Reach::bend` | whole for a run of a scenario. The way for sockets is missing |
| `14267eb30` | `13d85c196769` | mixes changed bones into a pose, of the engine | called by `142658690` | `Reach::bend` | whole |
| `1426840b0` | `1f4965b74e64` | puts changed bones into a pose, of the engine | called by `14267eb30` | `Reach::bend` | whole |
| `14154bf10` | `b9d491970888` | a place as it is seen from another one, of the engine | - | `poses::seen_from` | whole |
| `14154eaa0` | `da57d4bb02f9` | some direction at a right angle to another one, of the engine | called by `14263fb80` | `limbs::across` | whole |
| `14154ecc0` | `c7bef8f2ca4e` | the shortest turn between two directions, of the engine | called by `14263f400` | `limbs::shortest` | whole |
| `142a2eda0` | `bc999dbce1d7` | where a character goes, seen from where it looks (`CalculateDirection`) | native `CalculateDirection` | `poses::direction` | whole |
| `14154ea40` | `48b77f11e906` | a value on its way to another one, of the engine | - | `poses::nearer` | whole |
| `14154cd30` | `211ace0cb9b2` | puts an angle between two others, of the engine | called by `141062590`, `142640400` | `poses::within`, `Hands::swing` | whole |
| `141062590` | `3dbc9c41e318` | what the animation of a character needs in a frame (`AnimTick`) | writes +0x9ac and +0xc20 | `Being::notice`, `poses::turn_waist`, `poses::probe`, `poses::hanging` | whole; the timer that it starts only keeps the height (`HowHigh`) |
| `141072110` | - | that timer: notes how high the character was, at +0xc24, which nothing reads | set by `141062590`, not in the decompiled folder | `Clock::Looks` | whole [disassembled] |
| `142b399f0` | - | whether something falls (`IsFalling`), of the engine | movement table +0x560, not in the decompiled folder | `Figure::falls` | whole [disassembled] |
| `14268da20` | `f9c95954b69d` | lets both poses of a pair go on, of the engine | table of `TwoWayBlend` at `1441a3630` +0x10 | `dancer::shares` | whole for the models of the game, whose files have no switch and no curve for that |
| `14266c3f0` | `af374e1cb570` | the pose of such a pair, of the engine | the same table +0x18, calls `142a18850` | `dancer::join` | whole |
| `142a18850` | `8ea78b939fc5` | two poses together, of the engine | called by `14266c3f0` | `mixing::mix` | whole |
| `14268c720` | `0426b8a4e2db` | lets a pose and what is added to it go on, of the engine | table of `ApplyAdditive` at `14418db30` +0x10 | `Walker::turn`, `Hold::add` | whole for a run of a scenario. The shares by a switch or a curve are missing |
| `142667590` | `062eb30de1b1` | the pose of that, of the engine | the same table +0x18 | `Hold::add` | whole |
| `14265e710` | `3b2e6402d7b8` | the node that moves a bone, of the engine | table of `ModifyBone` at `144190080` +0xf8 | `poses::shift` | whole for a run of a scenario, which needs: only what the files use: a new place and an additional turn, both seen from the model |
| `14267c1d0` | `aa8f17a9dd16` | a list of poses begins anew, of the engine | table of `BlendListByEnum` at `144196430` | `Choice::restart` | whole |
| `142a5a820` | `f8c6f13ce763` | the states begin anew, of the engine | table of `StateMachine` at `1444f2650` | `Machine::restart` | whole |
| `142a644e0` | `6c5025235b22` | lets a sequence go on, of the engine | table of `SequencePlayer` at `1444f2410` +0xf0 | `dancer::go_on` | whole for a run of a scenario. Groups are missing |
| `1426893b0` | `bb23622a246a` | shows one moment of a sequence, of the engine | table of `SequenceEvaluator` at `14418ea50` +0xf0 | `Part::float` | whole for a run of a scenario, which needs: only the way that always takes the given moment |
| `142b98e10` | `eb1d22c88026` | gives a mesh a class of animations, of the engine | writes +0x6a8, called by `SetAnimClass` | `Skin::dress`, `Skin::keeps_class` | whole. Nothing happens if it is the same class |
| `142b9a920` | `3038cd522220` | gives a component another mesh with bones, of the engine | table of the mesh +0x8c8 | `Skin::dress` | what decides about the pose. Nothing happens if it is the same mesh |
| `142b94170` | `d7c5caddc2e5` | whether that class is for the skeleton of the mesh, of the engine | called by `142b90eb0` | `Skin::dress` | whole |
| `142b90af0` | `c602ccf97ff4` | the first pose of a mesh, of the engine | "InitAnim" | `Being::dress` | whole |
| `14104bd70` | `8dbcf2f06f6c` | where a weapon is in the hands of a model | calls the event `GetWeaponModelOffset` (`1413b8930`) | `graph::armed`, `Skin::held` | whole. It looks for the model by its name |
| `142bc6e80` | `1dd0fdbc3ce4` | a place as it is seen from a bone (`TransformToBoneSpace`), of the engine | called by `14322e2d0` | `Graph::grip` | whole for a run of a scenario, which needs: only the place |
| `142b17ae0` | `2fdc97d0c5a7` | the channel of a type of objects, of the engine | called by `142c51760` | `Walls::meets` | whole |
| `142b201b0` | `048ec81b59d9` | reads the channels, of the engine | "TraceQuery" | `Walls::meets` | whole for a run of a scenario, which needs: only the order of the types |
| `141075e70` | `27c4efc87965` | gives a character a platform of its own | writes +0xa80 | - | whole for a run of a scenario. Nothing that a scenario names calls it |
| `1417d7f80` | `3e90bc106d19` | makes room for a new object and fills it with zeros, of the engine | called by `1417d8790` | - | whole for a run of a scenario, which needs: only that |
| `14106dd50` | `4382c4156cec` | turns a character by the mouse | writes +0x9a4, called by `14113ab20` | `Arena::heed_mouse`, `Hands::follow` | whole |
| `1410a75f0` | `e8a670f38b00` | whether the level is `KovaaKSandbox` | compares with "kovaaksandbox" | - | whole |
| `141065900` | `8c75a001ea09` | the montage of the double jump | reads +0xde8 and "ow-throwingstars" | - | whole |
| `14103e930` | `f1ba6dbed804` | the montage of a dash | compares with "ow-lawbringer" | - | whole |
| `142a617a0` | `5c1bb1785f1c` | mixes the montages with the pose below them, of the engine | called by `14266c2e0` | - | without a montage, it gives the pose below back |

#### Lines and balls on their way through a map

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `142d2bfa0` | `a8d17f013552` | what a line meets first, of the engine | called by `14108d5a0`, `14108dc20` | `Obstacles::line` | whole |
| `142b1fd80` | `f2eefaac7eb4` | the same for a channel, of the engine | called by `142d2bfa0` | `Obstacles::line` | whole |
| `142b0afd0` | `766fba026c08` | asks the library of shapes for a line, of the engine | called by `142b1fd80` | `Obstacles::line` | whole |
| `142d14900` | `d3f5d1cf33de` | first thing that a ball meets on its way, of the engine | called by `141095ad0` | `Obstacles::first_halt` | whole |
| `142b28ba0` | `700275240c74` | the same for a channel, of the engine | called by `142d14900` | `Obstacles::first_halt` | whole |
| `142b0c240` | `1932685f9987` | asks the library of shapes for a ball, of the engine | called by `142b28ba0` | `Obstacles::halts` | whole |
| `142b0b9c0` | `866d8e2bb1ae` | asks the library of shapes for all that a moving body meets, of the engine | "GeomSweepMultiple" is in those that call it | `Solids::meet`, `Arena::trace` | whole |
| `142e97340` | `a8dcc7bc2a3c` | which hits count after they are found, of the engine: what a body is in does not end its way | only in a table of functions | `Obstacles::halts`, `Solids::meet` | whole |
| `1409d4820` | `a2f1994a2937` | what a prop does when a property changes | only in a table of functions | `map::json::add_prop`, `map/json.rs`, `stops_something` | whole |
| `142ec7d00` | `13acd6b53a3a` | writes into a query whether it asks for simple shapes or triangles, of the engine | called by `142b0afd0`, `142b0c240` | `Obstacles::stops_look` | whole. Five of its bits say whether a query can be ended by a hit, and those that look for several objects set one |
| `142e95d70` | `b8b00065f511` | whether a shape counts for a query, of the engine | called by `142e973d0` | `Obstacles::stops_look`, `Solids::touched`, `touch` | whole. What each kind of shape answers is in the settings of the game |
| `140a03030` | `687c0c42f126` | gives the engine the triangles of a mesh that a map brings along | only in a table of functions | `names` | whole |
| `141116e50` | `be4b6e83440a` | reads the faces of a block of an old map | of the reader of old maps | `Brush::triangles`, `map/reflex.rs`, `Brush::read` | whole |
| `142e92a90` | `70df55c0f039` | writes down how the triangles of a mesh are prepared, of the engine | called before `142ec7990` and `142ec7bc0` | `Shell` | whole for a run of a scenario, which needs: what its bits say |
| `142ec7990` | `8c85e518b4f6` | prepares the triangles, of the engine | of the engine | `Shell` | whole for a run of a scenario, which needs: what it passes on |
| `142ec7bc0` | `21d6f80eb420` | the same | of the engine | `Shell` | whole for a run of a scenario, which needs: what it passes on |
| `1429e7fd0` | `c07e41d8f0a9` | asks the library for that, without joining corners at the same place | of the engine | `Shell::names`, `Body::shell` | whole for a run of a scenario, which needs: the settings |
| `1429e8240` | `e3967fae5628` | the same | of the engine | `Shell::names`, `Body::shell` | whole for a run of a scenario, which needs: the settings |
| `142e973d0` | `66a450103cff` | asks before a query looks at a shape whether that counts | only in a table of functions | `Obstacles::stops_look` | whole |
| `142ae8e30` | `104427d32bf5` | settings of a query, of the engine | - | `Obstacles::line`, `Obstacles::stops_look` | whole |
| `142ea2320` | `34cb23fa879e` | puts the simple shapes and the triangles of a mesh on its body, of the engine | called by `142e8ebe0` | `Obstacles::with_meshes`, `made_scale` | whole |
| `142e9dfe0` | `c95746b28db3` | makes a shape for the library, of the engine | called by `142ea2320` | `Obstacles::with_meshes` | whole for a run of a scenario, which needs: its marks |
| `14231e580` | `49f3ae203285` | whether queries can meet a shape, of the engine | called by `142e9dfe0` | `Obstacles::with_meshes` | whole |
| `142ebe120` | `ba23c01d021c` | opens the pack with the prepared bodies of a mesh | called by `142e90520` | `meshes::bodies` | whole |
| `142e93180` | `e9e2540e6684` | stretches a box of a mesh | called by `142e9a1f0` | `Cuboid::body` | whole, for a mesh that nothing moves within its object |
| `142e9a1f0` | `522e62bb2395` | gives the library a box | called by `142ea2320` | `Cuboid::body` | whole |
| `142e9a410` | `b970c3a750e4` | gives it a convex body, or the mirrored one | called by `142ea2320` | `Placed::bodies` | whole |
| `142e9a000` | `751136732883` | gives it triangles | called by `142ea2320` | `Net::body`, `made_scale` | whole |
| `142e75c20` | `023f83176d05` | marks both kinds of shapes, of the engine | called by `142e776a0` | `Obstacles::stops_look` | whole for a run of a scenario, which needs: the marks |
| `142e8e1f0` | `c8d382a20edd` | new settings of a body, of the engine | - | `Obstacles::stops_look` | whole for a run of a scenario, which needs: the sides of triangles |
| `1409fee80` | `015084ae5ed1` | body of a mesh that a map brings along, of the engine | - | `map::json::filling` | whole for a run of a scenario, which needs: the kind of its sides |

#### Whom a bot looks at, and how it aims

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `14102f050` | `e0e8ac8acff9` | takes somebody as the target | called by `14103b710`, `14106bbf0` | `targets.json`: `meet` | whole |
| `14102ed00` | `aae2adf91bea` | takes a target and listens to its shots from then on | called by `14102f050`, `141038ae0` | `Seeker::take` | whole |
| `14103b710` | `f0934ebf9c85` | looks for targets through walls, each 0.5 s | called by `141032c70` | `targets.json`: `search`, `find` | whole |
| `14102b3b0` | `e9f7d56f7506` | has no target any more | called by `14102f7a0`, `141134b70` | `Aim::clear`, `Seeker::forget` | whole |
| `1433c31f0` | `07b86fc7e92b` | timer of the senses, of the engine | only in a table of functions | `targets.json`: `sense` | whole |
| `140d3fd20` | `60c53d4dd990` | switches the senses on | only in a table of functions | `Seeker::begin` | whole |
| `1417d0450` | `a965588d3bcd` | puts an object into the list of its class, of the engine | - | - | the order after an earlier run |
| `14109eea0` | `5cb3bb9e982f` | puts a character at the end of the list of the run | Blueprint `FPSCharacter`, when it begins to play | `Arena::all` | whole |
| `1414ad820` | `3f10c7bf36cc` | a random number that is never 1, of the engine | called by `140d3fd20` | `targets.json`: `begin` | whole for a run of a scenario. The arena draws one that can be 1, which changes nothing there |
| `1433ca4f0` | `1dae608e1022` | looks at all characters, of the engine | only in a table of functions | `targets.json`: `notice` | whole for a run of a scenario. Hearing is left out, because these bots never hear. It goes through the list of `1417cc840` (`142ae7fa0`, `1407cc020`, `1417cec90`) |
| `1433bda10` | `987c2028b1ad` | first values of the senses, of the engine | called by the first values of `KvKPawnSensingComponent` | `targets.json`: `notice` | whole. It only looks for players, which the Blueprint `FPSCharacter` switches off |
| `1433bf5c0` | `b6cd22d40db4` | whether somebody is close enough to be seen, of the engine | only in a table of functions | `targets.json`: `notice` | whole |
| `1433c1260` | `b9b0bda892f6` | whether the way to somebody is free, of the engine | only in a table of functions | `Walls::sees` | whole |
| `1433c10a0` | `ebf0be073d1e` | where the eyes of the senses are, of the engine | only in a table of functions | `Walls::sees` | whole |
| `143357940` | `5b0f1bf3f9e9` | whether the middle or the top of a body can be seen, of the engine | has the string "LineOfSight" | `Walls::sees` | whole |
| `14106e830` | `cd32b0e7b963` | whether two are in the same team | called by `14103b710` | `Seen::is_mate` | whole |
| `14106e7d0` | `88a3ebc18c27` | whether bots can have somebody as their target | called by `14102f050`, `141038ae0` | `Seen::is_targetable` | whole |
| `141026d40` | `724e3a347796` | aims at the target in a frame | called by `141038ae0` | `Aim::frame`, `aim.json` | whole |
| `141028860` | `68306a7fbb4a` | begins the next move of the hand | called by `141027390`, `141026d40` | `Aim::next_move`, `aim.json`: `choose` | whole |
| `141028aa0` | `1362b5450c6e` | how far that move goes, and how far it misses | called by `141028860` | `Aim::next_move`, `aim.json`: `stray` | whole |
| `141027450` | `49a9d6142aa0` | turns the bot along a move | called by `14102d740`, `14102d7b0` | `Aim::handle`, `aim.json`: `handle` | whole |
| `141027390` | `19b645da0669` | end of a move | - | `Aim::finish` | whole |
| `141029bb0` | `9704e8b4e6ad` | makes the three timelines of the aim: the first one with its own curve, the others with a straight one | called by `141023ce0` | `Aim::handle` | whole |
| `141025760` | `8cee63d75e02` | a new timeline, which ends with the last key of its curve | called by `141023ce0` | `Reel` | whole |
| `143041c30` | `0a21b4f8a88b` | gives a timeline a curve and who hears of its value, of the engine | called by `141029bb0`, `141023ce0` | `Aim::handle` | whole |
| `1410276f0` | `c89bf3703477` | end of a move that went too far | - | `Aim::finish` | whole |
| `141034670` | `f6173db078e2` | the hand is at the edge of its pad | called by `141027450` | `aim.json`: `lift` | whole |
| `141033fe0` | `ab1f6ef6bec2` | begins the time until a bot reacts to a new target | called by `14102ed00` | `aim.json`: `pause` | whole |
| `1410376b0` | `93927a608285` | ends all moves | called by `14102b3b0`, `14102ed00` | `Aim::halt` | whole |
| `14103a900` | `5f306524603a` | turns a bot | called by `141027450`, `141039f50` | `Aim::look` | whole |
| `141038750` | `f14cdfa91f92` | lets the first action of a queue run (+0xd18) | called at the end of `141038ae0` | - | whole for a run of a scenario. Nothing to play: only `141030250`, `141038710` and `14103bb20` fill the queue, which the actions `TBBAction…` of another kind of bot and two functions for Blueprints call. The controller of the bots of scenarios (`KvKAIController`) names none of them |
| `141038710` | `62f8ef5c041a` | puts an action into that queue | called by a function for Blueprints (`TestVectorEventDelegateCPP`) | - | whole for a run of a scenario. See `141038750` |
| `14103bb20` | `8961ea481b91` | the same with a text | called by a function for Blueprints (`WaypointEventDelegateCPP`) | - | whole for a run of a scenario. See `141038750` |
| `141030250` | `d4f6c65617b2` | the same | called by the actions `TBBAction…` | - | whole for a run of a scenario. See `141038750` |
| `14102d0a0` | `ab81a142b0c7` | empties the list of the bots of a rotation | called by `141032a70` | - | whole, only memory |
| `141034910` | `b14302270671` | sorts a table with keys anew when it grows | called by `14102ce40`, `14102d220` | - | whole, only memory |
| `1410260a0` | `556f0f0e8d74` | copies a list of profiles | called by `141035890` | - | whole, only memory |
| `14102aa00` | `04118981979c` | looks whether the way to the target is free | called by `141026d40`, `141039f50` | `aim.json`: `look` | whole |
| `14102f2a0` | `fbeda699254b` | how far shots may spread | only in a table of functions | `aim.json`: `predict` | whole |
| `14102ec30` | `09bd1cf17ed8` | what the edge of the pad adds to a miss | called by `141028aa0` | `aim.json`: `stray` | whole |
| `14103b270` | `06eb488343db` | expects where both will be | called by `14102ed00`, `14106bbf0` | `Aim::expect`, `aim.json`: `predict` | whole |
| `14102b7d0` | `5e2f40a1a34a` | corrects that | called by `141035ca0` | `Aim::correct` | whole |
| `14103b140` | `35c8f27983f8` | puts the ways that it expects into two curves | called by `14102b7d0`, `14103b270` | `Way::lead` | whole |
| `141036d80` | `5970e44a6716` | takes another aim profile | called by `141038090` | `Aim::turn_into` | whole |
| `141024c90` | `b0a61676299f` | the aim profile of a bot before it takes one | called by `141023ce0`, `141038090` | `controller.rs`: `plain_sight` | whole |
| `141039f50` | `fd5f104fc642` | aims as `Sniper` | called by `141026d40` | `Aim::snipe` | whole |
| `1410317d0` | `306855031116` | time before the shot of a `Sniper` | called by `141039f50` | `aim.json`: `snipe` | whole |
| `141037270` | `844ea733f079` | trigger of the style `Original` | called by `141026d40` | `aim.json`: `shoot` | whole |
| `14102a1b0` | `c16b8dfb93bd` | whether a bot may use its weapons | called by `141037270`, `141038ae0` | `Eyes`, `Being::uses_weapons` | whole |
| `1410a56f0` | `d31733e01609` | adds up two angles | called by `141027390`, `141028860` | `apart` | whole |
| `14304b1a0` | `c198c3df9340` | plays a timeline from its start, of the engine | called by `141027390`, `141028aa0` | `Aim::play`, `Reel::play` | whole |
| `143051fe0` | `7a1332f1ebae` | frame of a timeline, of the engine | called by `141038ae0`, `141075300` | `Reel::step` | whole |
| `14304f3a0` | `cf5dbb2d7a9f` | sets how fast a timeline goes, of the engine | called by `141028aa0`, `14103b270` | `Reel` | whole |
| `1411672d0` | `9251e05fe060` | whether a bot aims in its simple way | - | `controller.rs`: `may_be_simple`, `Being::load_sights` | whole |
| `141069740` | `4c6dee5e3fdf` | part of the body at which `Simple` looks | called by `141026d40` | `Arena`: `locks_head` | whole for a run of a scenario. The place while the player has no weapon is not defined in the game |

#### Reading a scenario

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `1411df3c0` | `98e9a1614776` | makes the bots of a run, or one alone for free play if the scenario is no challenge | - | `play/roles.rs`: `Crew`, `Prelude` | whole |
| `14106d8b0` | `96a4cf705ed4` | gives the player his profile once more as the level tells its scenario | calls `141070480` and `14106f870` | `Being::new`, `Arena::open` | whole |
| `14106f870` | `df7db1c7c937` | which character and which team the player has | called by `14106d8b0`, `14106f850` | `play/roles.rs`: `player` | whole |
| `14106d980` | `5260137c251b` | what begins anew for the player with a run: his counters, his lives, his weapons and his weight | on an event of the start, signed up in `141063870` | `play/roles.rs`: `player` | whole. In the arena, all of it is new then anyway |
| `14109fdf0` | `e7bad7a48086` | loads the map with its scale | called by `14109f560` | `play.rs` | whole for a run of a scenario, which needs: the scale |
| `1409db4e0` | `de0d9fefa4c8` | reads an object of the map | called by `1409d8f60` | `map/objects.rs`: `settle_place` | whole |
| `1409d8f60` | `bec9e2b87a30` | reads a cut block | only in a table of functions | `map/json.rs`: `mesh` | the corners |
| `1409c0820` | `cb6f5db03818` | makes a brush | called by `1411145a0`, `141118900` | `add_brush` | whole for a run of a scenario, which needs: when it does that, and that its scale comes after its body |
| `14111e810` | `787f0ff2ae96` | a new object for water | only in a table of functions | `add_water` | whole |
| `142ba2cc0` | `e26a630b5c4c` | usual settings of what shows a mesh, of the engine | called by `142cd4480` and others | `add_water` | whole for a run of a scenario, which needs: what it stops |
| `1409d1d60` | `7df622318907` | makes a part of the map, which the engine knows at once | called by `1409c0820`, `1409c11f0`, `1409c0b10` | - | whole for a run of a scenario, which needs: when it does that |
| `140a09e90` | `1c964ce92efa` | gives a mesh that a map brings along its body, at once unless +0x479 says otherwise, which nothing sets | called by `1409ffa60` | - | whole |
| `142b0ac70` | `32fe42d40bb6` | asks whether a line meets anything, of the engine | called by `142b1ff40`, `142b20080`, `142b23af0` | `Obstacles::stops_look` | whole for a run of a scenario, which needs: what it asks for |
| `1409e0210` | `f640edc22705` | puts an object of a map somewhere, with a turn of its angles | place +0x28 of the tables of all map objects | `turns::turn` | whole |
| `1415501f0` | `a99d08578be0` | a turn of a roll, a pitch and a yaw | called by `1409db4e0` | `turns::quaternion` | whole |
| `141554360` | `5e9dd37a40f4` | the pitch, the yaw and the roll of a turn | called by `1409db4e0` | `turns::angles`, `turns::arc_sine` | whole |
| `141553770` | `a2ba8ff4b4e8` | a turn of a pitch, a yaw and a roll | called by `1409e0210` | `turns::quaternion`, `turns::halved` | whole |
| `1414ad670` | `ccd2e9a050f2` | the angle whose tangent is a quotient | called by `141554360` | `turns::arc_tangent` | whole |
| `1414ad760` | `c9af29225ab9` | what is left of a number after whole parts of another one | called by `141554360` | `turns::wound` | whole |
| `1409e2c90` | `114f0c1ad879` | reads three numbers and multiplies them with the scale | called by `1409db4e0`, `1409d8f60` | `map/read.rs`: `scaled` | whole |
| `1409e2710` | `e7daecb4cc82` | splits a text at commas | called by `1409e2c90` | `file/json.rs`: `vector` | whole |
| `14116a9b0` | `1dd29a122ced` | loads a scenario: a wrapped file, or a text with a `.bin` next to it | called by `1411ed880` | `lib.rs`: `play` | whole for a run of a scenario, which needs: what keeps one from loading |
| `14149cbe0` | `c715436937db` | splits a text into lines | called by `141156650`, `141158220` | `file/format.rs`: `full_lines` | whole |
| `141156550` | `6d7a5331386d` | whether a line begins a value of several lines | has the string "<JSON>" | `file/format.rs`: `setting` | whole |
| `141156220` | `cbf51212bae1` | the lines of such a value | has the string "<JSON/>" | `file/format.rs`: `setting` | whole |
| `141156760` | `eac58612bfc0` | reads a wrapped scenario | has the number 0xf55bace6 | `file/recordings.rs`: `behind_text` | the recordings |
| `141157790` | `e1fc473493d5` | reads a `.bin` | has the number 0x4eeefa5e | `file/recordings.rs`: `read` | whole |
| `141156bf0` | `bda8761aa9dc` | reads a list of recordings by their names | called by `141156760`, `141157790` | `file/recordings.rs`: `named` | whole |
| `140d09960` | `7534714fb529` | reads a recording | has the number 0x54bea945 | `file/recordings.rs`: `recording` | whole |
| `1411de7c0` | `ea596d70aece` | makes a scenario that was chosen | called by `1411ed180` | - | whole for a run of a scenario, which needs: that it starts in free play |
| `1411f2e60` | `005693db9236` | starts a scenario in one of three ways, or remembers which one (+0x3a0) while its level still opens | called by `1411f27f0` | - | whole for a run of a scenario, which needs: what the ways are, and that |
| `1411defc0` | `820b8ec5e685` | switches a run on or off | called by `1411f2e60` | - | whole for a run of a scenario, which needs: when the bots are made |
| `141113970` | `fc5e7660946f` | reads the text of a JSON map | only in a call of `141111fe0` | `read/map.rs`: `read_json` | whole |
| `1411141c0` | `04c6628d1ebc` | checks the version of a JSON map | has the string "version" | `file/json.rs`: `is_loaded` | whole |
| `1409b7d20` | `22e9f7087cc8` | reads a version | has the string "%hhu.%hhu.%hhu" | `file/json.rs`: `version` | whole |
| `1411145a0` | `b38ff18bcd89` | reads the objects of a JSON map | has the string "gameObject" | `read/map.rs`: `read_objects`, `map/objects.rs`: `settle_names` | whole |
| `1409dc090` | `daf889487d0e` | reads the properties of an object | has the string "properties" | `map/objects.rs`: `settle_properties` | whole |
| `1409b6d60` | `92337c27a64f` | makes an object with the properties of its kind | called by `1409c0b10` | `map/objects.rs`: `settle_properties` | whole for a run of a scenario, which needs: the properties |
| `1409c11f0` | `03ba87ec0af0` | makes a prop | called by `1411145a0` | `map/objects.rs`: `settle_properties` | whole for a run of a scenario, which needs: the properties |
| `1409d2670` | `410ba920512c` | tells all objects of a map their properties again at the end | only in a table of functions | `common/waypoints.rs`: `target`, `map/objects.rs` | whole |
| `1409ffa60` | `aa2e0d8b6a24` | makes a section of a mesh | called by `1409d8f60`, `141118900` | `map/json.rs`: `section_triangles` | whole for a run of a scenario, which needs: the numbers of the corners |
| `141115c10` | `ac65e8e0659b` | finds the target of a jump pad | only in a table of functions | `common/waypoints.rs`: `target`, `map/reflex.rs`: `effect` | whole |
| `14111d550` | `e8790df33b37` | finds the target of a teleporter | only in a table of functions | the same | whole |
| `141118160` | `4b97474a1e24` | reads a line of an old map | has the string "global" | `map/reflex.rs`: `blocks`, `Entity::read` | whole |
| `1411187a0` | `7056cee524ce` | ends a block of an old map | called by `141118160` | `map/reflex.rs`: `read` | whole |
| `141116c40` | `7eb26ed8f286` | goes through the lines of an old map | only in a table of functions | `map/reflex.rs`: `read` | whole for a run of a scenario, which needs: the order |
| `141118900` | `7d9c702bb42c` | builds a brush of an old map: its place, its size, its triangles and their directions | called by `1411187a0` | `map/reflex.rs`: `Brush::add_to`, `Brush::triangles`, `Brush::origin` | whole |
| `1411161a0` | `7a9b75779c76` | whether such a brush is a box, and where that is | called by `141118900` | `map/reflex.rs`: `Brush::frame`, `Frame::least` | whole, but a mirrored box is turned as if it were not |
| `1411166e0` | `13de52d91d32` | whether some edges are the same | called by `1411161a0` | `map/reflex.rs`: `Brush::frame`, `Frame::least` | whole. Edges without a length count as the same |
| `1411175f0` | `8a2d105fcd14` | reads a setting of a mover of an old map | has the string "target" | `map/reflex.rs`: `Entity::read_text` | whole |
| `141117790` | `b636f87895e0` | reads a setting of a spawn point of an old map | has the string "loopingPath" | `map/reflex.rs`: `Entity::read` | whole |
| `141117e90` | `4dc35b183b5d` | reads a setting of a marker of an old map | has the string "position" | `map/reflex.rs`: `Entity::read` | whole |
| `141119d10` | `ef7436337009` | reads the angles of an old map | has the string "Vector3" | `map/reflex.rs`: `Entity::read_axes` | whole |
| `1410374f0` | `b7a4c08cf57a` | makes one bot | called by `1411df3c0` | `play/roles.rs`: `Crew`, `Arena::begin` | whole for a run of a scenario. The wait for its profiles is missing |
| `141032360` | `4b317a7fa26a` | which files an entry of `AddedBots` names | - | `play/roles.rs`: `stem`, `cast` | whole |
| `141032a70` | `1aa69c7bd77f` | next bot of a rotation | called by `141032360` | `Turns::next` | whole |
| `1410326b0` | `fe6501c278fc` | loads the dodge profiles of a bot and their recordings | called by `141032c70` | `controller.rs`: `repertoire` | whole |
| `141034ee0` | `d86233920a87` | removes a bot whose profiles are missing, or that has no life left. Without a character, it only ends the step of the controller | called by `141032360`, `141032a70` | `controller.rs`: `brain`, `Arena::take_away`, `Slot::has_file` | whole |
| `140d08220` | `54fefcf41067` | what a bot begins with, such as the character `Default` | constructor of the settings of a bot | `constants/kovaaks/settings/bot.json` | whole for a run of a scenario, which needs: the name of its character |
| `141065830` | `fe893914efdd` | takes away what belongs to a character that is destroyed | calls `1429f2780` five times | `Recorders::leave` | whole for a run of a scenario. Which things, not what each one is |
| `141053050` | `1eaca4ebf017` | destroys all abilities, before what holds them | calls `1429f2780` in a loop | `Recorders::leave` | whole |
| `14107f120` | `2df08ea19c44` | destroys all weapons, before what holds them | calls `1429f2780` in a loop | `Recorders::leave` | whole |
| `1433630c0` | `b633d61f1e57` | step of the part for actions, which ends itself if there are none | table of `PawnActionsComponent` | `Recorders::settle` | whole for a run of a scenario, which needs: how it ends |
| `14102e0d0` | `9def55da4f19` | destroys the controller of such a bot with the next timers | set as a timer by `141034ee0` | `Arena::take_away` | whole |
| `14102cdd0` | `d9032f374582` | destroys its character with it | table of the controller at `143ddd1f0`, +0x538 | `Arena::take_away` | whole |
| `1411af040` | `f9f33ce4d38b` | settings of a dodge profile | has the string "MaxTargetDistance" | `controller.rs`: `habit` | whole |
| `1411a6180` | `0db68176a3d8` | settings of an aim profile | has the string "MinReactionTime" | `controller.rs`: `sight` | whole |
| `141186140` | `1c2e690c243b` | turns the spawn offsets of old versions | has the string "ScenarioVersion" | `play/roles.rs`: `Draft::read` | whole |
| `141066280` | `8c90b245c919` | sizes of a body | called by `14102a330` | `play/roles.rs` | whole |
| `14175b7e0` | `895cf32d303d` | number of a choice | called by `1411af040` | `controller.rs`: `exact` | whole, but a name with that of its list before it (`List::Name`) and the last entry `List_MAX` of each list count in the game too (`1417596c0`), and not here |
| `1411a03e0` | `7014ae5366fc` | reads a number | called by `141183980`, `1411a6180` | `plain.rs`: `number` | whole |
| `14119d4a0` | `4ed8486be73f` | reads yes or no | called by `141183980`, `1411af040` | `plain.rs`: `flag` | whole |
| `1411a06a0` | `d7a4af105c3d` | reads a whole number | - | `plain.rs`: `whole` | whole |
| `1411a0730` | `a86d1a3eb521` | reads a list of whole numbers | called by `141183980` | `plain.rs`: `list`, `whole` | whole |

#### Timers

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `1430496d0` | `d88abc1a9660` | sets a timer, of the engine | called by `1410276f0`, `14102fd40` | `logic`: step `timer`, `Timers::set` | whole |
| `1430495b0` | `c8b2ba3c8290` | stops a timer, of the engine | called by `14106bbf0`, `141070d60` | `Timers::stop` | whole |
| `143049b40` | `5d8551432f8e` | sets a timer for the next frame, of the engine | called by `141026600`, `141064600` | `Ledger::add` with `When::Soon` | whole |
| `143051140` | `6e7c89956113` | runs the timers whose time has come, of the engine | called by `141075300`, `14107a500` | `Arena::run_timers`, `Timers::repeats` | whole |
| `14303e380` | `d2f2bf0ac723` | takes the first timer out of the heap, of the engine | called by `143051140` | `Timers::pop` | whole |
| `14106b370` | `46ac4f8a0ed2` | the timers that a character has of its own | called by `141074f00` | `Being::timers` | whole |
| `14102e5b0` | `f6d806d5ccc2` | the same for its controller | called by `141026600` | `Being::timers` | whole |
| `14108bdc0` | `34b34faa17aa` | the same for its weapons | - | `Being::timers` | whole |
| `141054d60` | `024947f1794f` | the same for its abilities | - | `Being::timers` | whole |
| `14136c840` | `3f05e4ba9983` | sets the time of characters, their controllers, abilities and weapons, but not of projectiles | called by `14136c960` | `Being::adapt` | whole |
| `142c656a0` | - | tick of the engine: ticks each world, then draws the picture | calls `142d51b00` | `Arena::draw` | that the picture comes last [disassembled] |
| `142d51b00` | `0c809fe4d028` | tick of the world, of the engine: the length of a frame | - | `Arena::frame` | the length, and the order of what it calls [disassembled]: seven groups of steps, of which five come before the delays (`142d49590`) and the timers, then the timers in seconds of the player, of which the game sets none, then what lives after all timers (`143051b80`), the camera, and the last two groups. After these, the queue ends (`143045860`), what is gone leaves the lists of the engine (`1430ad210`), what is drawn gets ready, and effects (`140cb9fa0`) and the search for ways (`1433005b0`) hear of it (`142d3fcd0`) |
| `142d37680` | `8666dbde7ca6` | tick of a delay of a Blueprint, of the engine | only in a table of functions | `lives.rs`: `count` | whole |

#### Weapons

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141097c80` | `fe3ed2ca01eb` | tick of a weapon | only in a table of functions | `arms.json`: `frame` | whole |
| `141085900` | `bd0be307a4ec` | tries to shoot | called by `141097c80` | `arms.json`: `pull` | whole. Its kind 3 (bursts with a pause of their own) never comes from a file, because `1411a1d40` turns it into 1 |
| `141087370` | `67dda2501f93` | charges a weapon | called by `141085900`, `1410954d0` | `arms.json`: `load` | whole |
| `14108cae0` | `9c1fc0c5416f` | how much it is charged | called by `141087370` | `arms.json`: `measure` | whole |
| `1410952d0` | `5424ab452d3d` | presses the trigger | called by `141040d20`, `14107f440` | `arms.json`: `press` | whole |
| `141094490` | `fd4b185328cd` | sets the ammunition within its limits | called by `141040d20` | `arms.json`: `ability` | whole |
| `141089190` | `cad8cd078a4b` | lets go of the trigger of an ability after 0.1 s | called by `141040d20` | `arms.json`: `ability` | whole |
| `1410954d0` | `feed0b4bad9c` | lets go of it | called by `14107e1c0`, `141080310` | `arms.json`: `release` | whole |
| `141085c50` | `61cd388f6254` | begins to reload | called by `141097c80` | `arms.json`: `reload` | whole. It also asks the mark of `14139b540` (`EnableBlockAllReloadMode`), which only the trainer of the game sets (`141236450`, called by its sessions for experiments, flicks, tracking and scoping below `14123f4e0`) |
| `1410974e0` | `6ca022464ec2` | reloads everything at once | called by `141085c50` | `arms.json`: `reload_whole` | whole |
| `141084770` | `02f6fec707c4` | end of that | - | `arms.json`: `rested` | whole |
| `1410901e0` | `02557ca3ae88` | begins to reload step by step | called by `141085c50` | `arms.json`: `step_first` | whole |
| `141090450` | `df4aa4ec42be` | a step of that | called by `141084400`, `1410901e0` | `arms.json`: `step` | whole |
| `141084400` | `2269e1d073b4` | goes on with the next step | only in a table of functions | `arms.json`: `step_again` | whole |
| `1410906d0` | `2c79a2e4c862` | end of the steps | called by `141084400`, `141090450` | `arms.json`: `step_last` | whole |
| `1410872d0` | `5f59600f953b` | ends reloading early | called by `14103cfc0`, `14103f120` | `Arms::cancel` | whole |
| `1410937a0` | `b18ec943483a` | ammunition for a kill | called by `141090ec0` | `Arms::win`, `arms.json`: `kill` | whole |
| `141093740` | `583c839e204b` | fills a weapon | called by `14103f120`, `14107f950` | `arms.json`: `fill` | whole |
| `14107fdc0` | `f5e2fa471fc6` | fills all weapons | called by `141073910` | `Arms::fill` | whole |
| `14107f950` | `939e722ac1fd` | fills all weapons after a respawn | called by the event of `141064600` | `Arena::respawn` | whole |
| `14107f2b0` | `e6b13a56c528` | takes the first weapon if the place in the hands is empty | called by `14107f950` | `Arms::load` | whole. The place is never empty then |
| `14108cc30` | `0722bafbf36b` | damage at a distance, with a charge and at the head | called by `1410786b0`, `141078a10` | `Harm::at` | whole |
| `14108ccd0` | `4bb2c21b05d2` | how damage falls with the distance | - | `Harm::at` | whole |
| `14107f440` | `c1ad822573e9` | pulls the trigger | called by `14107f3d0`, `141080570` | `Arms::pull` | whole |
| `141080310` | `c41b1280f0d9` | stops shooting | called by `141026d40`, `141037270` | `Arms::let_go` | whole |
| `14107e880` | `f0ae6138f745` | wants another weapon | called by `14102ab90`, `141038090` | `Arms::take`, `Arena::take_arm` | whole |
| `14107e1c0` | `d04b0e698638` | lets go of the last one for that and puts it away | called by `14107e880`, `14107f2b0` | `Arms::take`, `Arms::put_away` | whole |
| `141080570` | `8ef825a8a7d6` | tick of such a change | called by `1410804b0` | `Arms::frame` | whole |
| `14102ab90` | `a8ec20a35a55` | first weapon of a bot | called by `141032c70` | `change.json`: `take` | whole |
| `141038090` | `1fe87c1cd672` | next weapon of a bot | called by `141032c70` | `change.json`: `change` | whole |
| `1411cc4d0` | `cde7eec2952e` | splits a scenario into its sections and its map | has the string "ScenarioVersion" | `file/format.rs`: `Document::loaded` | whole |
| `1411a16c0` | `e72fce4b2166` | names of the characters of all bots | - | `play/adapting.rs`: `bodies` | whole |
| `140d28cd0` | `e19d3d6f19a2` | name of what the difficulty measures | - | `play/adapting.rs` | whole |
| `140d29350` | `4bd2065cd9f3` | name of whose time changes | - | `play/adapting.rs` | whole |
| `140d2aee0` | `edceac48e1ac` | limits of the difficulty, and whether bots keep their height | - | `play/adapting.rs`: `keeps_height` | whole |
| `14136b0b0` | `243d5a4c3e9e` | begins to adapt the difficulty | - | `Arena::begin_to_adapt` | whole |
| `14136a060` | `84f59d81c0a4` | gives a new bot the size and the time with which a scenario starts | - | `Arena::begin_to_adapt` | whole |
| `14136a7d0` | `00492f583a2b` | the call of that by an event | only in a table of functions | `Arena::begin_to_adapt` | whole |
| `140d41650` | `029b7c4720d0` | sends the event that a controller has made its character | called by `141034450`, which `14102ad60` and others only do without a character | - | whole. It never comes at a respawn or when a rotation goes on, so nothing changes the size there |
| `14136b350` | `cae62a62d2ba` | first state of the difficulty | - | `Adapted::new` | whole |
| `14136c700` | `88f3f6f8e057` | calls it with the time of the player | calls `14136bd00` | `Arena::adapt` | whole |
| `14136bd00` | `db2c67fc6494` | frame of the difficulty | - | `Adapted::tick` | whole |
| `14136ca30` | `2ca25a18a5fe` | how well the player does | called by `14136bd00` | `Adapted::success` | whole |
| `14136aa70` | `f4c036cfc668` | the characters that change | - | `Arena::adapts` | whole |
| `14136c960` | `f351ab1a4240` | changes the time of the bots or of the world | calls `14136c840` | `Adapted::paces` | whole |
| `14136a130` | `f8cab6925e4a` | counts a shot of the player | - | `Adapted::shoot` | whole |
| `14136a6c0` | `3d170264c768` | counts a hit of the player | - | `Adapted::hit` | whole |
| `14136a680` | `cebdd85a371d` | counts a kill of the player | - | `Adapted::kill` | whole |
| `14136b520` | `c0e62438578a` | listens to shots, hits and kills | - | `Arena::count_shot`, `Arena::count_hit`, `Arena::count_kills` | whole |
| `14138abe0` | `f0ed7b961367` | tells that somebody shoots | called by `141093290`, `14108ef50` | `Arena::count_shot` | whole |
| `14138ac90` | `297b05ca82cc` | tells that somebody hits | called by `14108ef50`, `14108aca0` | `Arena::count_hit` | whole |
| `14138ab30` | `4b89d0b1aacb` | tells that somebody kills | called by `14106bbf0` | `Arena::count_kills` | whole |
| `14138ad50` | `e802d372982c` | tells that a line of a shot hits nobody or only a wall | called by `141095ad0` | - | whole. Only `14107c7a0` listens to it in the code |
| `14107c7a0` | `c2dcb7feef98` | listens to hits and to lines that hit nobody, for how high the sound of a hit is | in the table `143ed8310` | - | whole. Only a sound |
| `141089aa0` | `8e8a077142dc` | the sound of a line that hits nobody, from the side of the bot that he looks past the least | called by `141095ad0` | - | whole. Only a sound: its count (+0x39c) and its last time (+0x398) decide nothing else |
| `141090ec0` | `5e986ce566da` | what a kill does to a weapon: ammunition, and its next shots do not count | calls `1410937a0` | `Arms::win`, `arms.json`: `kill` | whole |
| `141093260` | `b650d0caf1e7` | lets the shots of a weapon count again | - | `arms.json`: `count_again` | whole |
| `1411e9170` | `feb9f6df4e06` | begins a run: its speed and its time | calls `142c92bf0` | `play/adapting.rs`: `limits` | whole |
| `1411f3130` | `28a11bb83781` | begins a run after its countdown | called by `1411f2d90` | - | whole. It only asks whether the run may begin, and leads to `1411e9170` |
| `1411f5120` | `74c69af3a768` | asks whether a run may begin | called by `1411f3130` | - | whole. Nothing in it changes a character |
| `1411f48e0` | `bb83250e17d2` | sets the timer of the countdown | called by `1411f2d90` | - | whole. The arena begins when it is over |
| `1411eb120` | `75c93d05eda9` | tells everybody that a run has begun | called by `1411e9170`, `1411f2e60` | `Arena::begin` | whole. Weapons only stop reloading by it (`14108ab50`), and the player begins to count (`141136ae0`) |
| `1411f6ba0` | `ae630843a1d7` | lets the time of a run pass | - | `Arena::run_out` | whole |
| `1411ea850` | `fd9891afc289` | gives the player more time | - | `Arena::refill` | whole |
| `141031fb0` | `25c0e254dc0e` | loads the aim profiles of a bot | - | `Being::load_sights` | whole |
| `141071030` | `ea7360eb596f` | lets a character use its weapons or not | called by `141040760`, `1410407d0` | `Arena::return_trigger` | whole |

#### Shots

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141089360` | `4b341f04237a` | a shot that comes after a delay | called by `141085900`, `141087370` | `arms.json`: `fire` | whole |
| `141091260` | `d9705dee052e` | a shot, its ammunition, and the ones of `AlsoShoot` | called by `141089360` | `arms.json`: `shoot`, `load_rest`, `Arena::shoot` | whole |
| `14108eb30` | `fc2a8dc10a33` | spread of a weapon | called by `141097c80` | `arms.json`: `settle` | whole |
| `141097340` | `debb8a0e88b8` | spread between standing and moving | called by `14108eb30` | `arms.json`: `settle` | whole |
| `14108cb60` | `2d1ac40541b2` | direction within a round spread | called by `14108cee0`, `141093290` | `Arena::scatter` | whole |
| `14108e280` | `6834c19b395d` | direction within the other spread | called by `14108cee0`, `141093290` | `Arena::scatter` | whole for a run of a scenario. What is behind the end of the list of turns cannot be known |
| `14108e170` | `f18c4cebe95c` | view of the shooter for a shot | called by `14108cee0`, `14108d5a0` | `Arena::line` | whole |
| `14108d5a0` | `bc548d7b89d5` | direction in which a projectile starts | called by `141093290` | `Arena::start` | whole |
| `14108dc20` | `44b4aee1559a` | where a shot starts | called by `141093290`, `141095ad0` | `Arena::start`, `Arena::line` | whole |
| `14108cee0` | `965c384b5522` | where the line of a shot ends | called by `141095ad0` | `Arena::line` | what is behind the end of the list of turns cannot be known |
| `142d15410` | `f77e5a1b483c` | puts two turns together, of the engine | called by `141028aa0`, `14108cee0` | `Rotation` | whole |
| `14108ef50` | `81ec53baa411` | a shot that hits at once | called by `141091260` | `Arena::fire`, `Arena::settle` | whole |
| `141095ad0` | `de68face5001` | one line of such a shot | called by `14108ef50` | `Arena::send` | whole |
| `142d14380` | `4579607627ca` | all things that a ball meets on its way, of the engine | called by `141095ad0` | `Arena::pierce` | whole |
| `141088cb0` | `746c2928f457` | notes who was hit, and whether that was at the head | called by `141095ad0` | `Arena::note` | whole |
| `141084b80` | `cbf1ee2713f6` | adds up the damage of a shot | called by `141088cb0` | `Arena::note` | whole |
| `14108aca0` | `2f4b8c0349ec` | an explosion | called by `141077410`, `141095ad0` | `Arena::blow_up` | whole |
| `141085500` | `1f557109a30f` | stun, slowdown and moved aim after a hit | called by `141078440`, `14108ef50` | `Arena::affect` | whole |
| `141074b30` | `8a6259899cb6` | stuns a character | called by `141085500` | `Arena::affect` | whole |
| `141401c40` | `5e041ac3a087` | slows a character down | called by `141085500` | `Arena::affect` | whole |
| `141063300` | `37a461ffe123` | flat push | called by `14103cac0`, `1410786b0` | `Arena::shove` | whole |
| `140d0d050` | `43385c5709a7` | draws the push up of a melee hit | called by `14103cac0` | `Arena::shove` | whole |
| `140d0ccf0` | `c3118b976237` | draws its flat push | called by `14103cac0` | `Arena::shove` | whole |
| `140d0d740` | `a3a2892c72d9` | whether the spread of a weapon counts | called by `141090980` | `weapons.rs`: `has_spread` | whole |
| `1410982d0` | `179884504de4` | the spread may shrink again | called by `141091260` | `arms.json`: `decay` | whole |
| `141554090` | `cbc5c6f991ee` | turns a vector, of the engine | called by `14103e310`, `14108cee0` | `Rotation` | whole |
| `142b28520` | `e441a0cd664b` | whether a bullet is a line or a ball, of the engine | called by `142d11f20`, `142d14380` | `Arena::send` | whole |
| `142d35fd0` | `d44df6d26c8a` | who is in the ball of an explosion, of the engine | called by `14108aca0` | `Arena::blow_up` | in part: not the order of whom it finds, which comes from the library |
| `14108aad0` | `20015e869057` | what that does to each weapon of the character | only in a table of functions | `Arms::stun` | whole |
| `141451620` | `199993b603c7` | damage by a weapon | called by `14103cac0`, `14103e640` | `Arena::hurt` | whole |

#### Projectiles

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141093290` | `da05425b833e` | shoots projectiles | called by `141091260` | `Arena::fire` | whole |
| `141079750` | `d300283fa027` | makes a projectile | called by `141093290` | `Arena::launch` | whole |
| `141076e70` | `c49985cbe64b` | its start | only in a table of functions | `Arena::launch` | whole |
| `14108d9e0` | `223e3bc114fb` | its speed at the start | called by `141076e70` | `Arena::launch` | whole |
| `14107a500` | `5580adbfb440` | its frame | only in a table of functions | `Arena::move_darts`, `Arena::burn_darts` | whole |
| `141077e00` | `f8b9e7b358a9` | it hits something | - | `Arena::meet` | whole |
| `1410786b0` | `5b513fbc3553` | it hits a body | called by `141077e00` | `Arena::wound` | whole |
| `141078a10` | `c9cad6ee0447` | it hits a head | called by `141077e00` | `Arena::wound` | whole |
| `141078350` | `886a685b549f` | what both have in common | called by `1410786b0`, `141078a10` | `Arena::wound` | whole |
| `141078440` | `2402878a47f6` | effects of that, and whether it explodes or ends | called by `141078350`, `1410786b0` | `Arena::wound`, `Arena::stay` | whole |
| `141077410` | `c99ab59b0124` | it explodes | called by `141076e70`, `141078440` | `Arena::end_flight` | whole |
| `141077280` | `81f7713330d0` | it ends | called by `141077410`, `141078440` | `Arena::finish_dart` | whole |
| `141093940` | `6dfabcbee43f` | takes it off the list of its weapon | called by `141077410`, `141078440` | `Arena::has_darts` | whole |
| `140d0cc90` | `baa708c05c96` | draws a flat push up | called by `14108ef50`, `14108aca0` | `Arena::shove` | whole |
| `140d0cc30` | `fe662c3394b1` | draws a flat push to the side | called by `14108ef50`, `14108aca0` | `Arena::shove` | whole |
| `141072490` | `3971293f1b92` | body that only projectiles hit | called by `141065d70`, `141065ef0` | `Shells::fit` | whole |
| `142b80440` | `940fdae732cc` | numbers of its movement, of the engine | only in a table of functions | `arena_darts` in `constants/simulation.json` | whole |
| `142b9cf00` | `a24a2a9b18dd` | its movement in a frame, of the engine | has the string "ProjectileMovement" | `Arena::fly` | whole |
| `142b9c5c0` | `3cf1b8e705e9` | whether its movement goes on, of the engine | only in a table of functions | `Arena::is_pulled` | whole |
| `141077570` | `350e78d883b1` | looks for somebody to follow | called by `141076e70` | - | whole. It never finds anybody, because its line has no length |
| `142b88ce0` | `6a2c44c4ef96` | what changes its speed, of the engine | only in a table of functions | `Arena::pull` | whole |
| `142b89020` | `a9170e044130` | the part of that by which it follows somebody, of the engine | only in a table of functions | - | whole. Nobody is ever followed |
| `142b8dc30` | `5bd0b5f30301` | its gravity, of the engine | only in a table of functions | `Arena::sink` | whole |
| `142b90160` | `89ca0b0419f3` | it bounces, of the engine | only in a table of functions | `Flight::bounce` | whole |
| `142b88dd0` | `4c7fac7debc7` | speed after bouncing, of the engine | only in a table of functions | `Flight::bounce` | whole |
| `142b8f900` | `98597581859e` | a step of its movement hits something, of the engine | only in a table of functions | `Flight::bounce` | whole |
| `142b8fa60` | `bb3700d2844b` | goes on after a hit, of the engine | only in a table of functions | `Arena::deflect` | whole |
| `142b902f0` | `559fb315d7d7` | slides along something, of the engine | only in a table of functions | `Arena::slide` | whole |
| `142b9cb40` | `220d603ed007` | stops moving, of the engine | only in a table of functions | `Flight::stop` | whole |
| `141078f40` | `45c33190d850` | what stops it | only in a table of functions | `Arena::limbs` | whole |
| `140d0cd50` | `70e6a18b54f4` | draws that speed | called by `14108d9e0` | `Arena::launch` | whole |
| `14106e330` | `f755f984eb8e` | whether it hit the head | called by `141077e00` | `Arena::meet` | whole |
| `142b891f0` | `d0690f5dc205` | how far it goes in a time, of the engine | only in a table of functions | `Arena::fly` | whole |
| `142b898e0` | `75823c397d89` | its speed after a time, of the engine | only in a table of functions | `Arena::fly` | whole |
| `142b664b0` | `4bb914f192d4` | way out of what a projectile is in, of the engine | called by `142b38a30` | `Hit::exit` | whole |
| `142b88610` | `4c1f374054fe` | takes away what leaves the world, of the engine | only in a table of functions | - | whole. The map `KovaaKSandbox` turns it off |

#### The weapons of a character

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `14107f3d0` | `71a266f4df64` | shoots, and ends the protection after a respawn | called by `141026600`, `141026d40` | `Arena::use_trigger` | whole |
| `14107e6f0` | `93796255930a` | whether a character may shoot | called by `141026d40`, `141037270` | `Being::can_fire` | whole |
| `14107f790` | `2784f159c7b5` | weapon in the hands | called by `141026d40`, `141037270` | `Arms::plain` | whole |
| `14107f9b0` | `b19ad2d54e3c` | loads the weapons of a profile | - | `Arms::load` | whole |
| `1410804b0` | `4535473f920c` | tick of all that belongs to the weapons | has the string "WeaponHandler.Tick" | `Arena::arm` | whole |
| `1411a1d40` | `c1a999e1ace3` | the category of a weapon | has the string "IsBurstWeapon" | `weapons.rs`: `category` | whole |
| `1411bb960` | `1a06e5916081` | reads the profile of a weapon from a file | has the string "TimeBetweenShots" | `weapon/hits.rs`: `shot_pause`; `weapons.rs`: `number_of` | the parts for the times between shots, of which it never reads less than 0.01 s, and for the sights |
| `1411a08d0` | `814e8220f7a6` | the pattern of the bullets | - | `weapons.rs`: `list` | whole |
| `141026600` | `eabb55fd4e72` | the shot of a `Sniper` | - | `Arms::release_soon` | whole |
| `14106dfc0` | `d966f2c0cfa9` | whether something keeps it from shooting, 1 | called by `14107e6f0`, `14107f3d0` | `Being::can_fire`, `Being::uses_weapons` | whole |
| `14106e8c0` | `b9cb3cec3534` | whether something keeps it from shooting, 2 | called by `14107e880`, `141080310` | `Deck::fights` | whole |
| `1410741c0` | `879e59bf03aa` | ShouldSkipTurnUpdates: whether a stun or a recording with places that turns a character keeps hits from turning its view | only in a table of functions, for the Blueprint `FPSCharacter` | `Arena::flinch` | whole |
| `141048070` | `99c773a0f9b1` | whether a recording sets places | called by `1410741c0` | `Deck::places` | whole |
| `141049960` | `57f2f86f2f4e` | whether a recording shoots | called by `141026d40`, `14102a1b0` | `Deck::fights` | whole |
| `14106e310` | `65093f7457bc` | whether two are in different teams | called by `141039790`, `14108ef50` | `Arena::adapts`, `Arena::count_hit` | whole |
| `14107f220` | `1efe5fdd74ac` | loads them when the character gets another profile | only in a table of functions | `Arms::turn_into` | whole |
| `14107fef0` | `9e0f463e2b39` | puts them down before that | called by `141028600`, `14107f9b0` | `Arms::turn_into`, `arms.json`: `put_down` | whole |
| `141090980` | `eca72dbcde1c` | gives a weapon another profile | called by `14107f9b0`, `14107fd30` | `Piece::turn_into`, `arms.json`: `renew` | whole |
| `14108ab50` | `1f2a1a5683ba` | ends reloading then | only in a table of functions | `arms.json`: `put_down` | whole |
| `14108cd40` | `e84405f521a2` | length of a frame for a weapon | called by `141097c80` | - | whole for a run of a scenario, which needs: it only matters above 2,000 frames per second |
| `1410872b0` | `860f0fe8680f` | whether a weapon can be changed now | called by `141080570` | `Arms::change` | whole |
| `141094140` | `48ffb25415c4` | looks through the sights, which are another profile | called by `141084660`, `14108be50` | `arms.json`: `aim`, `swap` | whole |
| `1410944f0` | `ba6dec0adb80` | begins or ends a charge | called by `14107eb30`, `14107fef0`, `141080570` | `arms.json`: `hand_over`, `sights_turned` | whole |
| `141094550` | `31688ecd4a16` | does not any more | called by `141089810`, `141090980` | `arms.json`: `aim_from_hip`, `swap` | whole |
| `141094520` | `ddcff63e2c9e` | switches reloading on and off | called by `141084770`, `1410906d0` | - | whole for a run of a scenario, which needs: only read |
| `141085f40` | `3f3d10e99120` | start of a weapon | only in a table of functions | `Piece::new` | whole |
| `141081ba0` | `944bbcb61213` | numbers of a weapon without any settings. Its step is off until one is loaded | has the string "DefaultSceneRoot" | - | whole for a run of a scenario, which needs: only read |
| `141071f70` | `16ebf9fea519` | how much a charge slows the character down | called by `141087370` | `Arms::burden` | whole |
| `141071020` | `77380b8cbb2e` | how much the sights slow it down | - | `Arms::burden` | whole |
| `141073840` | `e28abfbb04f9` | another factor of its speed | - | - | whole for a run of a scenario, which needs: only read |
| `14106e740` | `33762c8bd363` | whether something keeps it from moving, such as a stun, but not whether it is hidden or dead | Blueprint `FPSCharacter`, as a key is pressed | `Figure::press` | whole |

#### Keys, view and camera of the player

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `14107fe10` | `612d4cfe6ece` | key for reloading | called by `141472300` | `Arena::reload` | whole |
| `141053b10` | `2b246733ab68` | key of an ability | called by `1413a8600` | `Figure::hold_skill`, `Skills::press` | whole |
| `1411375f0` | `bc0ade3889fd` | turns the view up, unless the character is hidden | called by `141413be0` | `Arena::heed_mouse` | whole |
| `14106dbd0` | `03a5ddb9e135` | the mouse up and down, unless the aim assist keeps it | called by `1411375f0`, `1414058d0` | `Arena::heed_mouse`, `Hands::follow`, `Hands::press` | whole |
| `141092540` | `7a77e78986f6` | how far the player has turned up himself since a shot | called by `14106dbd0`, `141476980` | `Arms::turn` | whole |
| `142e751f0` | `9eff75c1bdc3` | gives a turn to the side to the controller, of the engine | - | `Hands::follow` | whole |
| `142e752b0` | `059a0314c0ef` | the same up and down, of the engine | - | `Hands::follow` | whole |
| `142ec1960` | `2e41d73cbf1c` | adds up the turns to the side of a frame, of the engine | - | `Hands::follow` | whole for a run of a scenario. Without the factor of the user |
| `142ec23c0` | `c95caeba7a27` | adds up those up and down, of the engine | - | `Hands::follow` | whole for a run of a scenario. Without the factor of the user |
| `14309ead0` | `136deef3c832` | all input of a frame: keys, mouse, then the view, of the engine | - | `Arena::use_grips` | whole for a run of a scenario, which needs: the order |
| `14307bf50` | `6784abad19da` | sorts the key events of a frame by their number and then by the binding, of the engine | called by `14309ead0` | `Arena::use_grips` | whole for a run of a scenario, which needs: the order  |
| `14113b9d0` | `d59c89120d9b` | turns the view after the input | - | `Hands::swing` | without `14113b4e0` |
| `142edf750` | `51b234bccb0a` | turns the view by what was added up, of the engine | called by `14113b9d0` | `Hands::swing` | whole |
| `142ed5750` | `39b086eaa1ef` | how the camera limits a turn, of the engine | - | `Hands::swing` | whole |
| `142ed2660` | `a63b20b08e94` | limit up and down, of the engine | - | `Hands::swing` | whole |
| `142ebd620` | `05e84cc2698a` | takes the limits of the view: 89.9° up and down, of the engine | called by `14112ee20`, `141410e20` | `ArenaHands`: `steepest` | whole |
| `142af8400` | `0c7b49e5ec89` | the camera of a player takes its place and turn, of the engine | called by `1429f04e0`, +0x540 | `Hands::focus`, `Arena::focus` | the turn. The camera of the game stays as it is if no angle differs by more than 0.0001 degrees (`143babb50`), which is missing. The rest is for headsets and lenses |
| `142edd080` | `611d7e717bf0` | frame of a controller, of the engine: first keys, mouse and view, then its own part, and then it forgets what would still turn the view | - | `Arena::lead`, `Hands::forget_jolts` | whole for a run of a scenario, which needs: the order |
| `142ed45c0` | `ca937c80c00d` | keys, mouse and view, of the engine | called through the table of the controller, +0xaa8 | `Arena::lead` | whole for a run of a scenario, which needs: the order |
| `142edeed0` | `c2137064e58e` | lets the camera look, of the engine | called through the table of the camera, +0x688, by `141139a20` and at the end of a frame by `142edf380` | `Hands::focus` | whole for a run of a scenario, which needs: the order |
| `142edf380` | - | lets the camera of a controller look, if it has one, of the engine | called by `142d51b00` at the end of a frame, not in the decompiled folder | `Arena::focus` | whole [disassembled] |
| `142eca630` | `4837a2b2171f` | the same, without its first question | called by `142edeed0`, +0x720 | `Hands::focus` | whole for a run of a scenario, which needs: the order |
| `142edfb00` | `8b324e9a96dc` | the same for whom it looks at | called by `142eca630`, +0x750 | `Hands::focus` | whole for a run of a scenario, which needs: the order |
| `142ee03c0` | `1e39ef173477` | asks the character for its camera, of the engine | called by `142edfb00`, +0x818 | `Hands::focus` | whole |
| `1429f04e0` | `6ae1739fb252` | asks the first camera of a character that is in use, of the engine | called by `142ee03c0`, +0x5b8 | `Arena::choose_camera` | whole |
| `142e79440` | `52c6259685b6` | turns the body like the view, of the engine | called by `142edf750`, +0x6f8 | `Hands::swing` | whole |
| `142b9b950` | `764dcbdf6e68` | turns a part to a direction of the world, of the engine | called by `1407d1550`, `1409e3080` | `Rig::look` | whole |
| `141028d70` | `9d2569c2466d` | turns a bot along its curve, with body and camera | called by `141038ae0`, `141455a10` | `Pilot::turns_to_point` | whole |
| `1433648e0` | `65071de919f2` | a controller looks where its character does while nothing has its focus, of the engine | - | `Rig::follow` | whole for a run of a scenario. Without a focus, because nothing sets one |
| `143362a40` | `978eb5ba5782` | tick of such a controller, of the engine | called by `141038ae0` | `Rig::follow` | whole |
| `141071380` | `b1871da45ad2` | chooses the camera in the eyes or the one behind the character | called by `1410717e0`, `1410880a0` | `Arena::choose_camera`, `Figure::level_sight` | whole |
| `142c992d0` | `c5eb9c29e470` | moves the arm of a camera, of the engine | - | `Arena::place_camera`, `Arena::clear_way` | whole, without delays, which no profile has |
| `142c984b0` | `4caa5d9915ae` | tick of the arm, of the engine | - | `Arena::place_camera` | whole |
| `142c80ee0` | `65b7b8bf3668` | where the end of the arm is, of the engine | - | `Rig::place` | whole for a run of a scenario, which needs: the place of the end |
| `142c6f3f0` | `458ae5297ff4` | usual numbers of an arm, of the engine | - | `ArenaShots`: `camera` | whole for a run of a scenario, which needs: the radius and the channel |
| `14103fb80` | `0b02588d7595` | brings a character back along its way: its place and its view | - | `Arena::go_back`, `Trail::view` | whole |
| `14113ba30` | `0c04a68a5f8e` | shows hits, shots and damage of the weapon in the hand | called by `141080570` | `Arms::counted` | whole for a run of a scenario, which needs: hits and shots |
| `142b9b5b0` | `5397a55662e5` | puts a part somewhere and turns it as a whole, of the engine | called by `141064600`, `142b4a9e0` | `Figure::face`, `Lean::turned` | whole for a run of a scenario, which needs: the turn |
| `142b9b8d0` | `9371a8596c3e` | keeps the turn of a part against that on which it hangs, of the engine | called by `142b4a120`, `142b9b950` | `Figure::face` | whole |
| `142bf0fc0` | `74a57b33cf04` | tells a controller where its character is and looks, of the engine | called by `142ed8cf0` | `Figure::face` | whole |
| `142ed8cf0` | `17c17635b55b` | the same for the player, of the engine | - | `Hands::appear` | whole |
| `142e7b140` | `d2a4e21167ee` | where the controller of a character looks, of the engine | called by `1407ce730`, `1407cfc50` | `Arena::turn_of` | whole |
| `1410400e0` | `2745b1900b75` | remembers a place for an ability that leads back | writes to +0x410, +0x420 and +0x430 | `Trails` | whole |

#### Sights and recoil

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141083fe0` | `a5ece93c3588` | step of the way of the sights | called by `14108a980` | `Arms::see`, `arms.json`: `sights_step` | whole |
| `14108be50` | `a696b17a2f94` | sights are up at once | called by `1410910f0` | `arms.json`: `look_at_once` | whole |
| `1410910f0` | `c90ada9c6689` | begins their way | called by `14108a440` | `arms.json`: `look` | whole |
| `14108c080` | `72f1cec283f4` | end of their way down | called by `14107fef0`, `141084660` | `arms.json`: `sights_off` | whole |
| `14107eb30` | `15a196932d71` | raises and lowers them in a frame | called by `1410804b0` | `Arms::sight`, `arms.json`: `sights` | whole |
| `1410809a0` | `a53815a473f6` | wants the sights | called by `1414727d0` | `Arms::want_sights`, `arms.json`: `want_sights` | whole |
| `141080a30` | `c3ea62b33f78` | does not want them any more | called by `1411387f0`, `141472860` | `Arms::want_sights`, `arms.json`: `leave_sights` | whole |
| `141089810` | `2615e550ca6e` | lowers them | called by `141065350`, `14107e1c0` | `Arms::lower`, `arms.json`: `lower`, `lowered` | whole |
| `141094650` | `ba2e2bad113b` | how large they show things, and how far the mouse turns | called by `141085f40`, `14108be50` | `Arms::zoom` | whole for a run of a scenario, which needs: with the usual settings of the user |
| `14113bf90` | `9ebe004eaf29` | how far the mouse turns with all factors | called by `141083fe0`, `141089810` | `Arena::shown` | whole for a run of a scenario, which needs: the factor of the sights |
| `141138c30` | `49174d31209b` | takes the factor of the sights for that | called by `141083fe0`, `141089810` | `Arena::shown` | whole |
| `141097810` | `c68a14a479df` | draws the recoil of a shot | called by `141091260` | `arms.json`: `recoil` | whole |
| `141098100` | `207a51dc4cf8` | step of that | called by `1414773a0` | `arms.json`: `recoil_on` | whole |
| `14108d3c0` | `dd16cd5ec48b` | how far shots go beside the view by the recoil | called by `14108cee0`, `141093290` | `Arms::lean` | whole |
| `141084510` | `02bc4aaa914a` | step of the recoil of a list | called by `14108a9d0` | `arms.json`: `kick_step` | whole |
| `14108a8d0` | `e1515d824d46` | end of its way up | - | `arms.json`: `kick_end` | whole |
| `141080aa0` | `557a7e391404` | the same for a timeline that is over at once | called by `14108ac20` | `arms.json`: `kick_end` | whole |
| `14108aa20` | `e7b7e5953dcd` | step of the 0.1 s after a cap | - | `arms.json`: `kick_on` | whole |
| `14108ab80` | `bb06313ec883` | end of these | - | `arms.json`: `kick_on` | whole |
| `14108e780` | `b99227d03982` | lets the recoil of a list go back | called by `141097c80`, `1414761f0` | `arms.json`: `kick_back` | whole |
| `141093e80` | `0bab4a4b8c8d` | factor for crouching and sights | called by `141084cc0`, `141091260` | `arms.json`: `kick` | whole |
| `141084e20` | `8caa9aa26624` | recoil up, of which the view does a part | called by `141080aa0`, `141084510` | `arms.json`: `kick_up` | whole |
| `141084ff0` | `b8ea86cbbe15` | the same to the side | called by `141080aa0`, `141084510` | `arms.json`: `kick_right` | whole |
| `142bdb4d0` | `c3e3afbd75ef` | value between two points of a curve, of the engine | called by `142bdadc0`, `142beb1e0` | `curve` | whole for a run of a scenario, which needs: for cubic curves |
| `141070350` | `e1e77ec6a4cc` | begins to turn the view after a hit | called by `141085500`, `141407160` | `Jolts::punch` | whole |
| `14106b720` | `5a20b2542010` | step of that | called by `141405270` | `Jolts::flinch` | whole |
| `14108c400` | `b4983283aec4` | how far shots go beside the view by that | called by `14108b880`, `14108cee0` | `Jolts::lean`, `Arena::scatter` | whole |
| `14108e530` | `8dd80b65867e` | the same for a landing | called by `14108b880`, `14108cee0` | `Jolts::lean`, `Arena::scatter` | whole |
| `14304fe10` | `71c030b9c3c8` | starts a timeline, of the engine | called by `140b2eec0`, `14102f7a0` | `Jolts::sway` | whole |
| `1430424c0` | `a747faed88fb` | the same as a component, of the engine | called by `14304fe10` | `Jolts::sway` | whole |
| `143051a80` | `796aaa211fbb` | tick of a timeline, of the engine | - | `Jolts::sway` | whole |

#### Help for the player

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `141139a20` | `44ffa61ca7a8` | the controller's own part of a frame: the camera, the aim assist and the trigger bot | - | `Arena::lead`, `Arena::help`, `help.json`: `frame` | whole |
| `1411dedc0` | `4468bf440ce5` | whether a challenge runs | called by `141012ff0`, `141015010` | `Arena::help` | whole for a run of a scenario, which needs: always, in the arena |
| `1411ded80` | `325a989228b6` | GetBotSpawnMode: 0 in free play, else 1 | only in a table of functions, for the Blueprint `FPSCharacter` | `Arena::die` | whole |
| `141132d50` | `4c17a0e8583e` | looks for a target | called by `141139a20` | `Arena::seek` | whole |
| `141064000` | `fb960bc87614` | lowers toggled sights when the player jumps | bound to the event `InputJumpPressed` of the Blueprint `FPSCharacter` | - | whole. It does nothing without `ToggleADS`, which is a setting of the player |
| `141139bb0` | `7cc9b6439c7f` | turns the view to it | called by `141139a20` | `Arena::turn_to`, `Assist::step` | whole |
| `141135700` | `0d3d73331f40` | the place at which it aims | called by `141132d50`, `1411373c0` | `Arena::goal` | whole |
| `141135c20` | `1daee05415f8` | settings of the weapon in the hand for this | called by `14106dbd0`, `14106dd50` | `Assist` | whole |
| `1411330e0` | `02045007291d` | begins to help | called by `14107f1a0`, `14107f440` | `help.json`: `begin` | whole |
| `141133300` | `a111bf799bf1` | ends that | called by `14107f440`, `141080310` | `help.json`: `end` | whole |
| `141134de0` | `083e4243f2e8` | begins a break | - | `help.json`: `break_off` | whole |
| `141135100` | `98ef814c0961` | end of the break | - | `help.json`: `go_on` | whole |
| `14107f1a0` | `f9c118a8041c` | begins to help after `AABackOnTimer` | set as a timer of the character (+0x4d0) by `14107f440` | `Clock::Late` | whole |
| `141138c40` | `4b4bbb9be7e7` | the key for the help, and the one that keeps shooting | - | `Arena::hear` | whole for a run of a scenario. Without the second one, which has no key |
| `14113a720` | `b78f835396e2` | frame of the trigger bot | called by `141139a20` | `help.json`: `watch`, `take` | whole |
| `141297d80` | `44ec10f5e943` | the score of a run | called by `141293e20`, `1412a10f0`, `14138a500` | `Arena::points` | whole |
| `14106b300` | `381d1001efbc` | adds up shots, hits and damage of the weapons in the hands | called by `141293e20`, `141297d80` | `Arena::counts_weapon`, `count_bullet`, `count_mark` | whole |
| `141084a50` | `9fd06d036041` | counts the damage of a hit | called by `1410786b0`, `141078a10`, `141084b80`, `14108aca0` | `Arena::count_damage` | whole |
| `14106db10` | `beb62e35482a` | counts that somebody reloads | called by `141085c50` | `arms.json`: `reload`, `Arms::reloaded` | whole |
| `1411ef8b0` | `b0137096f2e5` | how much time is left, in seconds of the game | called by `141297d80` | `Arena::points` | whole |
| `1411de770` | `fed043cc8f18` | points for the distance | called by `141297d80` | `Score::way` | whole |
| `14136c260` | `ea09f9077aa7` | mean size of the bots | called by `14136b0b0`, `14136bd00` | `Adapted::worth` | the number |
| `14136c330` | `54895a784c74` | mean speed of the time | called by `14136b0b0`, `14136bd00` | `Adapted::worth` | the number |
| `141131fd0` | `f9aae09b6915` | makes the controller of a player: every how many seconds the distance is measured (+0x608) | - | `ArenaScore`: `every` | whole for a run of a scenario, which needs: that |
| `1411326c0` | `581deaa8a7dc` | begins to count at the start of a run | called by `141136ae0` | `Arena::begin_score` | whole for a run of a scenario, which needs: the distance and the strafes |
| `141137770` | `3c9d0718bea0` | measures the distance, if the keys fit | set as a timer by `1411326c0` | `Arena::measure_way`, `Score::walk`, `Score::fits` | whole |
| `1411376c0` | `7e7bc739309d` | the key of the target to a side, for this | called by `141137770` | `Score::heed` | whole |
| `141139380` | `cad08a3dcc6c` | both keys of the target | called by `141137770` | `Score::heed` | whole |
| `141134090` | `0e6e193298c1` | adds the way since the last time | called by `141137770` | `Score::walk` | whole |
| `141138770` | `7deb3fdc5d8f` | leaves that way out | called by `141137770` | `Score::walk` | whole |
| `141136990` | `48d9b2c44af9` | begins the way anew with a life | listens to the event at +0x578 of the character, which `141064600` sends | `Arena::begin_way` | whole |
| `141134070` | `648ef5de9622` | a bot that waits for its next life is no longer the one whose keys count for the distance | called by `14102a1f0` | `Arena::unmark` | whole |
| `14305bfb0` | `ca9c3bf0b30a` | lets the engine collect what nobody needs any more, after 60 real seconds, of the engine | called by `142d51b00` | - | whole. A target without a life is gone by that, but when depends on what was before the run |
| `143064f20` | `06bf687681c6` | after how many seconds, of the engine | called by `14305bfb0`, `143063be0` | - | whole |
| `143063be0` | `6636c6521aed` | lets it do that at the end of this frame, of the engine | called by `1411f4a60` | - | whole |
| `1411f4a60` | `f5f808829c52` | begins the session anew, which does that | called for the key `ResetSession` | - | whole |
| `142b19340` | `52a58ea0cff8` | step of a part of something: its time is that of what it belongs to (+0x98), of the engine | in the table `1443e2430` | `Arena::beat_of` | whole |
| `14107bd70` | `9dee7bad7092` | begins to count strafes | called by `1411326c0` | `Score` | whole |
| `14107c2c0` | `4b434836c79d` | frame of the strafes | in the table `143de95f8` | `Arena::count_strafes`, `Score::strafe` | whole |
| `14107bb80` | `65d29f18bd55` | begins a strafe | called by `14107c2c0` | `Score::begin_strafe` | whole, without its bar on the screen |
| `14107a9f0` | `b36a1416eef7` | gives the points for one | called by `14107c2c0`, `1414190e0` | `Strafes::factor`, `Strafes::add` | whole, without its sounds. A limit up to 1e-8 is none |
| `14107ae60` | `19b0a8088520` | whether a bot is there | called by `14107c2c0` | `Arena::count_strafes` | whole |
| `14107b100` | `f354b3f40249` | the key that counts for strafes | called by `14107bb80`, `14107c2c0` | `Arena::count_strafes` | whole |
| `14107c270` | `72d0901af8ff` | ends the counting of strafes | called by `141136790` | - | whole. The strafe that still goes on gives nothing |
| `14119dbb0` | `777b5584df03` | reads `DistanceScoreCondition` | called by `14117ba70` | `play/worth.rs`: `step` | whole |
| `1413a15b0` | `67a67d9b6061` | frame of the game itself: reckons the score for the screen | - | `Arena::still` | whole for a run of a scenario, which needs: that |
| `1412a10f0` | `40c0d6a703fb` | writes the score down for the screen | called by `1413a15b0` | `Arena::points` | whole |
| `140d363c0` | `2751552c07ce` | accuracy on the screen | called by `140d3ba90` | `core/tally.ts` of the page | whole |
| `140d365b0` | `18f75195476e` | score in a minute | called by `140d3bb80` | `core/tally.ts` of the page | whole |
| `140d41eb0` | `a31f44fb8866` | seconds of the run for the screen, in real time | called by `1413a15b0` | `core/tally.ts` of the page | whole for a run of a scenario, which needs: that |
| `1414219c0` | `e7352f13c866` | every how many seconds the screen takes new numbers | - | `core/tally.ts` of the page: `SAMPLE` | whole for a run of a scenario, which needs: that |
| `14113a330` | `c1c9045674dd` | shoots for the player | called by `14113a720` | `help.json`: `shoot` | whole |
| `1411372d0` | `9926451594a1` | whether nothing is between two, on the channel Visibility | called by `14113a720`, `141139bb0` | `Arena::look_along` | whole |
| `141132b00` | `91fe316839dc` | what is straight ahead | called by `14113a720`, `141412b80` | `Arena::ahead` | whole |
| `141075b90` | `87aae691de30` | where a projectile would meet somebody | - | `Arena::foresee` | whole for a run of a scenario. Without the picture of it |
| `141069c50` | `1ae18f1b8f9b` | the same for a time | called by `141075b90`, `141404a90` | `Arena::meeting` | whole |
| `141065a60` | `2ebba581b43f` | from where that is reckoned | called by `1410702e0`, `141075b90` | `Arena::meeting` | whole |
| `1410803f0` | `3e6aba5f838c` | lets go of the trigger and ends the help | called by `141048c90`, `14106d980` | `Arms::let_go`, `help.json`: `release` | whole |

#### Abilities

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `14103cfc0` | `d668b9cc2a2e` | begins a melee hit | only in a table of functions | `Figure::begin_strike`, `Arena::carry_out` | whole |
| `14103cac0` | `94512eea6989` | a melee hit meets somebody | - | `Arena::slash` | whole |
| `14103c640` | `01e4886721ba` | end of a melee hit | - | `Swings::end` | whole |
| `14103e640` | `fe5103cad41d` | a dash meets somebody | - | `Arena::slash` | whole |
| `141040d20` | `8a6d349250e7` | an ability that shoots | only in a table of functions | `Arena::shoot_gun`, `Arms::can_shoot`, `arms.json`: `ability` | whole |
| `1410402a0` | `0ccc22d5fa11` | begins to lead back to earlier places | only in a table of functions | `Figure::begin_recall`, `Arena::begin_recall` | whole |
| `14103ec20` | `3b766a778084` | begin of a dash that takes some time: view, keys, weight and weapon | only in a table of functions | `Figure::arm_dash`, `Figure::begin_dash` | whole |
| `1410532b0` | `54576ec10849` | tells all abilities about a respawn, of which only those that lead back do something | listens to an event that `141064600` sends (`141053c10`) | `Trails::forget` | whole |
| `141053ef0` | `5e4e7c057e9f` | keys of all abilities in a frame | only in a table of functions | `Arena::press_skills`, `Arena::each_skill`, `Figure::feel_keys`, `Figure::use_key` | whole |
| `142bb4e90` | `5bc1b85ea7a4` | place on a curve through some points, of the engine | called by `141028860`, `141028aa0` | `recall.rs`: `along` | whole for a run of a scenario. Without constant speed, which the way back does not use |
| `142ba7710` | `a2dc5b0dd913` | direction of such a curve at its points, of the engine | - | `recall.rs`: `slope` | whole for a run of a scenario, which needs: for the kind of points that the way back has |
| `140c32b30` | `0ab398db7dbe` | value of a curve between two points, of the engine | called by `142bb4e90` | `recall.rs`: `along` | whole for a run of a scenario, which needs: for the kind of points that the way back has |

### Read, not translated

Somebody has read these, and what they do is in `docs/porting-followup.md`, mostly in C-109. The simulation does not do it yet, or only a part of it. A row moves up as soon as its function is translated.

#### Shots

| Address | Fingerprint | What it does | How to find it |
|---|---|---|---|

#### Projectiles

| Address | Fingerprint | What it does | How to find it |
|---|---|---|---|

#### The weapons of a character

| Address | Fingerprint | What it does | How to find it |
|---|---|---|---|

#### Abilities

| Address | Fingerprint | What it does | How to find it |
|---|---|---|---|
| `14103e580` | `1a26fa7ee21e` | turn of a dash | - |
| `14103fce0` | `dd37461c151a` | forgets the places of an ability that leads back, but leaves its memory as it is, so a way back without any place still finds the oldest health of the time before: `Trail::forget` | called by `14103f5a0`, `14103f8b0` |
| `141073180` | `57eec56bdfe6` | loads the recording that comes with each respawn: `Nature::first` | called by `1410717e0` |
| `1410700a0` | `94b2c5a0da64` | lets nothing hurt a character (`OverrideInvulnerable`), which only the Blueprint `FreeplayManager` names | called by `141406d70` |
| `141054eb0` | `b786356a0c33` | fills the charges at the start | - |
| `141071050` | `327506e9d771` | protection by an ability | called by `1410402a0` |
| `1410640d0` | `3d49126e89f0` | lets a character fly or walk, for a script, which no code of the game calls | - |

#### Others

| Address | Fingerprint | What it does | How to find it |
|---|---|---|---|
| `141134b70` | `6d01eb415f03` | all bots forget a player who gets hidden. Never in a run, because its two callers look at `1411f16d0` first | called by `141138020`, `141137d40` |
| `141138020` | `e6d8aa9d41bb` | hides the player, or shows him again, while no run is played | called by `141138c40` |
| `141137d40` | `a03b9d66bc47` | looks through the eyes of the next character while no run is played | called by `141138c40` |
| `1411f16d0` | `4dc1849f0df5` | whether a run is played | called by `1410294b0`, `141138020`, `141137d40` |
| `140d40e80` | `49f6b9fd12fe` | lets all controllers begin anew (`1410322c0`) as the mark +0x330 is cleared. The start of a run (`1411defc0`) calls `140d40e20` instead | called by `1411eeba0`, `1411f0d70` |
| `14111f140` | `31cdd7d01153` | makes a waypoint, whose pause is 0 until a map says something else, also for that to which `ReturnToSpawn` leads | - |
| `14103eea0` | `5076e65b8bef` | makes the timeline of a dash, with a length of 1 | called by `14103db50` |
| `141049920` | `73bd71cc3af7` | whether a recording moves the character | called by `14102a330`, `1410391e0` |
| `141049940` | `c3c5ac575cda` | whether a recording turns it | called by `141026d40`, `141028860` |
| `1411368e0` | `a9811123c89c` | the controller of the player ignores its keys | - |
| `1411f1750` | `630cb97d018d` | whether a scenario runs | called by `141064600`, `141070990` |
| `14102d880` | `a3f25c4612bf` | timer of the aim: passes its share of a move to `141027450`, 1 | only in a table of functions |
| `14102d740` | `856a0f0e619e` | timer of the aim: passes its share of a move to `141027450`, 2 | only in a table of functions |
| `14102d7b0` | `6e8ef9928ef7` | timer of the aim: passes its share of a move to `141027450`, 3 | only in a table of functions |
| `1410a7320` | `40627ba07f00` | controller of the player | called by `14102a1f0` and many others |
| `14109f9a0` | `bcf6971b707b` | takes a character out of the list of all, only when it is destroyed: no Blueprint calls it by its name `RemoveCharacter` (`14140c210`) | called by `141065830`, `14140c210` |
| `14104c8a0` | `db824007c01e` | shape of a pillar, for the preview of skins | - |
| `14104d0d0` | `99b0bb437a9b` | shape of a box, for the preview of skins | - |
| `14104d4b0` | `ecce68b0c4d3` | shape of a ball, for the preview of skins | - |
| `1411116b0` | `6e7dd48aaaae` | finds the actors of a map | called by `1410367b0` |
| `142d36520` | `ca7344784d55` | first thing that a ball meets for some kinds, of the engine | called by `141064600`, `14106e520` |
| `142d40540` | `e1708c040c78` | adds a second way out to a first one, of the engine | called by `142d431e0` |
| `142a0c4e0` | `9c10d908b27d` | tick of an actor, of the engine | called by `141053ef0`, `1410550e0` |
| `142a08970` | `91dfd3df06f0` | hides an actor or shows it, of the engine | - |
| `142d49590` | `a51fbf0c1568` | runs the delays of Blueprints, of the engine | called by `142a0c4e0` |
| `142d52a80` | `95a8bca935df` | runs one of them, of the engine | called by `142d49590` |
| `14304e390` | `ae561e5a3b68` | runs a group of ticks, of the engine: `Arena::frame`, whole | only in a table of functions |
| `14304bb50` | `1d713da1111c` | adds what was made in this frame to them, of the engine | called by `14304e390` |
| `142bc43d0` | `516245ff06bb` | makes a curve, of the engine | called by `14103b140` |

#### Reading files

| Address | Fingerprint | What it does | How to find it |
|---|---|---|---|
| `141167c10` | `6ced4e245996` | loads a bot | called by `141032360`, `141032a70` |
| `1411680d0` | `15064c394f45` | loads a rotation of bots | called by `141032360` |
| `141168690` | `af0fed09ccf2` | loads a character | called by `14106f7a0` |
| `141183980` | `a4d0277772d3` | settings of a scenario | has the string "Timelimit" |
| `141166fd0` | `fd2c3990d7b4` | settings that a file leaves out | - |
| `14115e2a0` | `116a962873d8` | makes the object that has them | called by `141166fd0` |
| `1411a12f0` | `e34301a13815` | reads a list of names | called by `141183980` |

#### Settings of the user and marks

| Address | Fingerprint | What it does | How to find it |
|---|---|---|---|
| `1410a75f0` | `e8a670f38b00` | whether a scenario is played | called by `14103f120`, `1410512e0` |
| `1410a74b0` | `00f26bc4e232` | a mark that stops the aim assist (+0x25f) | called by `1410eaaa0`, `141135560` |
| `1413a1080` | `e614976857d7` | sets that mark | called by `14101db10`, `14120e120` |
| `1411defc0` | `820b8ec5e685` | says whether a run counts (+0x312) | called by `1411e9170`, `1411eb6a0` |
| `1411df0b0` | `56b05fcf2717` | changes the kind of play (+0x311) | called by `1411f6170`, `141438240` |
| `1411eb6a0` | `dce65674f771` | a run is given up | called by `141145b20`, `1411550f0` |
| `140d40320` | `bc97a2112124` | tells everybody who listens that (+0x150 of `ScenarioBroadcastReceiver`) | called by `1411eb6a0` |
| `14107f260` | `238f0d62d6c3` | passes that on to the weapon in the hands | bound to it by `14107e2b0` |
| `141093a50` | `4af341cb1934` | ends the timers of a weapon then | called by `14107f260` |
| `1411eb120` | `75c93d05eda9` | begins to play a scenario | called by `1411e9170`, `1411f2e60` |
| `140d41cb0` | `2685c12006f5` | tells everybody who listens that (+0x48 of `ScenarioBroadcastReceiver`) | called by `1411eb120` |
| `141093bc0` | `2ebe0677d618` | lets a weapon begin anew then | called by `14106d980` |
| `1411ec590` | `5209c670421d` | a run is over | called by `1411f1e60`, `1411f1fb0` |
| `14112f050` | `df4380c23d1d` | field of view of the user, with the limits of a scenario | called by `141094650`, `14112f680` |
| `14112f660` | `63913bcec2c2` | another one for the sights | called by `141083fe0`, `14108be50` |
| `14112f680` | `a302ce594385` | gives it to the camera | called by `141071380`, `14107f2b0` |
| `14112f040` | `343abbbc61ba` | the usual one again | called by `14108c080`, `1412ffba0` |
| `1411de8d0` | `b2ffe09be41c` | limits of a scenario for it | called by `14112f050`, `14112f680` |
| `14112ee80` | `b8e3537096c4` | usual scale of it | called by `14112f050`, `1412889b0` |
| `14134ace0` | `0003cc8988db` | scale with a name | called by `14112f050`, `1412889b0` |
| `14134f6c0` | `0322b8f96577` | turns a number of a scale into degrees | called by `14112f320`, `14112f680` |
| `1411310b0` | `f4972f4c0577` | settings of the user for a weapon | called by `141136610`, `14113bad0` |
| `141178720` | `87185bf51037` | reads these from a file | called by `1411c3e70`, has the string "ZoomSensMultiplier" |
| `140d2cc90` | `fab3284aa344` | makes these with their usual values | called by `1411310b0`, `141178720` |
| `141136610` | `856390a0af8a` | the same for the weapon in the hand | called by `141090980`, `141413820` |
| `1411384d0` | `04e723b8040d` | begins to keep shooting without the key | called by `141139470` |
| `141136eb0` | `b5bb1efbb6be` | whether the key for shooting is held | called by `14106d980`, `1411368e0` |
| `1411394e0` | `aeb0ba442a85` | view of the user between two frames, for a shot | called by `141091260` |
| `14113b4e0` | `38ccb4df91fa` | notes these views | called by `14113b9d0` |
| `14107fe70` | `f5e2fa471fc6` | lets all weapons of a character count hits and shots anew | called by `141070480` |
| `141093b90` | `794f6b9c8c1a` | the same for one weapon | called by `14107fe70` |
| `141070480` | `72c2c7858053` | lets a character count everything anew, as a run begins or as it gets a profile | called by `14106d8b0`, `14106d980` |
| `1411de7c0` | `ea596d70aece` | loads a scenario, which begins as free play (+0x311) | called by `1411ed180` |
| `141139470` | `8b1f9d0f09b0` | looks at the key for shooting after a menu | called by `141136990` |

### Assets and settings

These have no address. They were unpacked from the game and read as text.

| What | What it says |
|---|---|
| Blueprint `FPSCharacter` | order of the tick of a character, crouching, deaths, respawns, ammunition for a kill, slowdown by a hit |
| Blueprint `KvKAIController` | what the controller of a bot starts |
| Blueprint `FirstPersonProjectile` | body of a projectile |
| Blueprint `BP_WeaponHandler` | only looks and the zoom of the sights |
| Blueprints `SpawnableHurtKillVolume`, `SpawnableJumpPad`, `SpawnableTeleporter`, `TriggerRespawner`, `MapGenerator` | the zones of a map |
| `DefaultEngine.ini` | which kinds of things stop each other |
| `ProfileDefaults` | values of settings that a file leaves out |
| Curve `StartAimAtTargetCurve`, meshes of the bodies | how a move of the aim begins, and that a cylinder has eight sides |

### Functions of KovaaKs that those above call

These were only found through their callers.

| Address | Fingerprint | What it does | How to find it | In AimPort | Read |
|---|---|---|---|---|---|
| `1411b5550` | `a687e5c5702d` | reads a whole scenario: its values, sections and map | called by `14116a9b0` | `Document::loaded`, `play/plain.rs` | whole |
| `1411b2bf0` | `e0d53209fd11` | reads a movement ability | called by `141169d50` | `play/abilities.rs` | whole |
| `1411b77e0` | `e01a8d02093e` | the player's own settings of a weapon | called by `1411c3e70` | - | whole. Nothing of a scenario is in it |
| `141185650` | `8e0b916d14b4` | reads a jetpack | called by `1411a9180` | `constants/kovaaks/settings/character.json` | whole |
| `141182b10` | `ce51bd9e878e` | reads the size, the head and the hiding of a body | called by `1411a9180` | `play/roles.rs` | whole |
| `1411a8ab0` | `be0bdb7f8899` | reads a rotation of bots | called by `1411680d0` | `play/roles.rs` (`cast`) | whole |
| `14119de80` | `718ccbebce75` | reads how a field of view is measured | called by `141178720`, `141183980` | - | missing. It only changes the picture |
| `14119ef80` | `96395e6b5a27` | reads the kind of a sensitivity | called by `141178720` | - | whole. Only the player's own settings have one |
| `14119eb90` | `ce6d13f5b8e2` | reads the picture of the sights | called by `141178720`, `1411bb960` | - | whole. It only changes the picture |
| `14119e720` | `1a7a27bb9dc8` | reads the look of a projectile | called by `1411bb960` | - | whole. It only changes the picture |
| `14119ff30` | `573bb2c85e35` | reads the kind of a charge | called by `1411bb960` | - | whole. Nothing asks for it (C-107) |
| `14119f880` | `c4a994bff2d8` | reads the kind of movement of the arms with a weapon | called by `1411bb960` | - | whole. It only changes the picture |
| `14119d7c0` | `e0c652b70856` | reads the kind of aim of a bot | called by `1411a6180` | `play/controller.rs` (`sight`) | whole |
| `14119f400` | `fded72835fd9` | reads the sound of a shot | called by `1411bb960` | - | whole. It is only heard |
| `14119e570` | `86894e8d3309` | reads what a bot does when it sees the player | called by `1411af040` | `play/controller.rs` (`habit`) | in part: the choices were not compared line by line |
| `141169690` | `473324213992` | finds a melee ability by its name | called by `141053330` | `play/plain.rs` (`find`) | whole, but not from files of others |
| `14116bd80` | `8aa9925d58f4` | finds a weapon ability by its name | called by `141053330` | `play/plain.rs` (`find`) | whole, but not from files of others |
| `14116b6f0` | `6c982f69b7d4` | finds a sprint by its name | called by `141053330` | `play/plain.rs` (`find`) | whole, but not from files of others |
| `14116a340` | `3ccfb3efa1f1` | finds a way back by its name | called by `141053330` | `play/plain.rs` (`find`) | whole, but not from files of others |
| `14116c900` | `de96023c5a33` | finds the player's own settings of a weapon | called by `14113bad0` | - | whole. Nothing of a scenario is in it |
| `141119f90` | `a97edeb6c31d` | reads three numbers of an old map | called by `141116e50`, `141117790` | `map/reflex.rs` (`point`) | in part: with one axis that is no number, all three count as none |
| `14111f760` | `a4a7cabf7224` | fills the list of the kinds of objects in old maps | called by `1411215b0` | `map/objects.rs` | in part: the table was not compared |
| `14115e710` | `bfb62644ed75` | the values of an empty scenario | called by `141167c10`, `1411680d0` | `constants/kovaaks/settings/scenario.json` | whole |
| `14104e180` | `076a500e1201` | chooses the parts of a body that are shown | called by `1410512e0` | - | whole. No shot asks for it |
| `14104dd70` | `7aabfdd874bb` | chooses the parts of a body that shots can hit | called by `14104d970`, `1410512e0` | `Shells::limbs` | whole |
| `141081110` | `baae6b5318a5` | sorts the targets of an explosion if there are many | called by `141081530` | `Arena::blow_up` | in part: only the owner comes first, the others keep their own order |
| `14106b930` | `c0fe8023153f` | locks all characters for 3 s after a run | called by `141063870` | - | missing. Nothing plays after a run |
| `1411f4b40` | `79e55bb71b98` | gives everybody a new life by a key | called by `1411f4a60` | - | missing. It does nothing during a run that counts |
| `141136fa0` | `5a0dd63b947c` | asks Windows whether the key for shots is down | called by `141136eb0` | - | whole. It belongs to the computer |
| `14113bfe0` | `dc6d802a7fdb` | the sensitivity of the player with a weapon | called by `141089810`, `14108a440` | - | whole. It belongs to the settings of the player |
| `1410810a0` | `12f226d1d48a` | draws one of a list of sounds | called by `141085c50`, `141089aa0` | - | whole. It uses up a random number, but the chance of a run cannot be repeated anyway |
| `14102ff10` | `f18aaccb5ef4` | tells others the name of a movement profile | called by `1410294b0`, `141031a00` | - | whole. Nothing that plays hears it |
| `14102b720` | `e3fae2a577ab` | the time until the next movement profile | called by `141031a00`, `141035600` | `constants/kovaaks/pilot.json` | whole |
| `14102e620` | `b682a0cf7ef0` | sets the chance of abilities | - | - | not sure: only a Blueprint can call it, and none was found |
| `1410490c0` | `5152b1e0846f` | begins to record a movement | called by `141048830` | - | whole. Only the player's own recordings use it |
| `141028440` | `5c0d494d582f` | gives a bot of the skills training a brain | called by `14125aef0` | - | whole. No scenario begins that training |
| `14107e620` | `04f0c76050ff` | tells others that the weapon has changed | called by `14107f9b0`, `14107fd30` | - | in part: who hears it was not followed |
| `141076cc0` | `ab5d173cff6d` | notes a hit of a projectile for the statistics | called by `141077e00` | - | in part: who reads the list was not followed |
| `14136c640` | `e53746ab8dc2` | tells others how well the player does | called by `14136b0b0`, `14136bd00` | - | whole. `Arena::adapt` does what it changes |
| `1411efd30` | `d0dc9aef5c29` | how many seconds are left | called by `1411e9170`, `1411ea850` | `Arena::run_out` | whole, but by the frames and not by the clock of the computer |
| `141094060` | `4e16cba97451` | counts a hit of the player on another team | called by `1410786b0`, `141078a10` | `Arena::count_hit` | whole |
| `14107b190` | `4f43f2e28f53` | rounds the key of a strafe | called by `14107bb80` | `Arena::begin_strafe` | whole |
| `141062520` | `9c61333fbce9` | adds up damage for the statistics | called by `14103cac0`, `14103e640` | - | whole. Only `1410925e0` reads it |
| `14102b1c0` | `1a691d986125` | after an answer to a wall: blocks the next one for 0.35 s | called by `141035ca0` | `swap`, `unblock` in `constants/kovaaks/pilot.json` | whole |
| `141031180` | `4244c5f081d7` | sets the time until a bot answers a wall | called by `1410390f0` | `notice`, `answer_block` in `constants/kovaaks/pilot.json` | in part: K29 |
| `141031de0` | `1ff999a08a86` | the time until a bot draws again whether it wants abilities | called by `14103a640` | `wish` in `constants/kovaaks/wishes.json` | whole |
| `1410308a0` | `4930eb24176a` | the time until a bot answers a hit | called by `14102cc10` | `hit`, `answer_hit` in `constants/kovaaks/pilot.json` | whole |
| `141031350` | `290ad52b25e2` | the pause after a bot has seen the player | called by `141038ae0` | `sight_cooled` in `constants/kovaaks/pilot.json` | whole |
| `141030530` | `9e950c3c4045` | the time until a bot answers what it sees | called by `141038ae0` | `react_to_sight` in `constants/kovaaks/pilot.json` | whole |
| `141030fc0` | `fad79fa87e27` | the time after which a bot dies because it sees the player | called by `141038ae0` | `die_by_sight` in `constants/kovaaks/pilot.json` | whole |
| `1410306f0` | `db6e91b519da` | the time until the aim of a bot sees somebody | called by `14102aa00` | `look`, `see` in `constants/kovaaks/aim.json` | whole |
| `141073f40` | `a2d8625e0cf6` | connects the time line of the crouch with its curve | called by `14105d270` | `zones/stance.rs` | whole |
| `141037cf0` | `4b2d5e8a22af` | turns a bot ahead or back | called by `141027920` | `turn_ends` in `constants/kovaaks/pilot.json` | whole |
| `1410363a0` | `495d98382d7a` | begins the times of both directions of a bot | called by `14102f7a0`, `141037730` | `start_clocks` in `constants/kovaaks/pilot.json` | whole |
| `141078e90` | `63ec57b87692` | begins to show a projectile beside its way | called by `141079000` | - | missing. It only moves what is seen, not what hits |
| `141048760` | `48b3e47e4128` | sets a recording back to its begin | called by `141048a40`, `141048b60` | `Deck::play`, `Deck::start` | whole |
| `141032a00` | `878d7370bcb8` | gives the controllers their profiles again | called by `14109f8b0` | - | not sure: nothing was found that calls it |
| `141033a80` | `8e42e6049aa3` | the answer of a bot to a collision | called by `1410333f0` | `answer_collision` in `constants/kovaaks/pilot.json` | whole |
| `14102b160` | `92ec56c29053` | stops that answer | called by `141035ca0` | `swap` in `constants/kovaaks/pilot.json` | whole |
| `141137f80` | `f1c992f89a96` | a key for flying up without a collision, which works in every frame | called by `141138c40` | - | missing |
| `14102af00` | `dec0e37a21ec` | stops the time until the next profile | called by `141027920`, `141062060` | `leave_keys`, `after_first` in `constants/kovaaks/pilot.json` | whole |
| `14102ebe0` | `3e988d88b211` | which way counts for a bot that follows the keys of the player | called by `141027920` | `follow_keys` in `constants/kovaaks/pilot.json` | whole |
| `141048080` | `b1a2992eb528` | begins a recording by its name | called by `141048b60`, `141048bf0` | `Deck::play` | whole for a run: only the player begins one by its name |
| `141048250` | `322b69bf8e79` | begins a recording that is there already | called by `141048a40` | `Deck::play`, `Pilot::change` | whole |
| `14103fe60` | `932ff96f743a` | makes the time line of a way back | called by `14103f8b0` | `Arena::go_back`, `frame` in `constants/kovaaks/abilities.json` | whole |
| `1410a1010` | `631577b82672` | adds the turn of the mouse to a view | called by `14113b4e0` | - | missing. Only the setting `SubtickMouseInput` needs it, which is off at first |
| `141076e20` | `1f198d951baf` | notes whom a projectile has hit already | called by `1410786b0` | - | in part: what an old entry does was not followed |
| `141095020` | `9d7096098369` | makes the time line of the sights | called by `141081ba0` | `sights_go_on` in `constants/kovaaks/arms.json`, `Arms::see` | whole |
| `141094ac0` | `d3398c8cbbf7` | makes the time line of a reload of the whole magazine | called by `141081ba0` | `constants/kovaaks/arms.json` | whole |
| `141094810` | `fcd30ad3a629` | makes the time line of the recoil | called by `141081ba0` | `kick_step` in `constants/kovaaks/arms.json` | whole |
| `141094d70` | `3eadf4bcf188` | makes the time line of the factor after a limit: from 0.25 to 1 in 0.1 s | called by `141081ba0` | `constants/kovaaks/arms.json` | whole |
| `1413ee8c0` | `b7269b62c0ec` | lets the Blueprint read an old map | called by `14109fc50` | `read/map.rs` | whole |
| `1411199e0` | `d2e8b42725f6` | adds an object of an old map to the world | called by `141119b50`, `141119c60` | `map/reflex.rs`: `Entity::add_to` | whole |
| `141036ea0` | `1a4c0761b6a3` | lets a bot hear of waypoints, jumps and crouches | called by `1410294b0` | - | in part: who tells it and what that does was not followed |
| `140f29020` | `fe41c97cc633` | multiplies two turns, of the physics | - | `Rotation::after` | in part: 64 bits and another order of steps |
| `140f3ad70` | `4bf0da0693f4` | adds an entry of 24 bytes to a list with free places | - | - | whole. Only a container; the last freed place is filled first |
| `141023910` | `8813b3ead442` | signs up a function for an event of the controller of a bot | - | - | whole. Only fills a list; no sender of these events found in the controller |
| `141029290` | `ed75f9724300` | lets go of jumping and crouching, then waits before the next of both | - | `pilot.json`: `pause_keys` | in part: the drawn time is not worked out in steps of 32 bits |
| `14102f370` | `c4e48b5cd56e` | copies the names of the weapons of a character | - | `play/weapons.rs`: `names` | whole |
| `141030a60` | `e98ec647068a` | forgets the damage after a time, or at once without one | - | `pilot.json`: `hit`, `forget_pain` | whole |
| `141030c40` | `9ea328e6bc3b` | begins the pause after a reaction to damage | - | `pilot.json`: `hit`, `cool_down` | whole |
| `141031c10` | `9c13e30f60a0` | begins the time until the next turn ahead or back | - | `pilot.json`: `turn_ends`, `start_clocks` | whole |
| `1410331d0` | `615cefae24ad` | turns because of a wall, then takes no notice of walls for 0.35 s | - | `pilot.json`: `answer_block` | in part: ours begins the 0.35 s before the turn, not after it |
| `1410359f0` | `2d26fae129c2` | draws the time until the next turn to the other side | - | `pilot.json`: `start_aside` | in part: the time is not worked out in steps of 32 bits |
| `141035c40` | `d5de4dc69b8f` | lets a bot notice walls again and stops its answer to one | - | `pilot.json`: `unblock` | whole |
| `1410393e0` | `ed3d4c8496ba` | presses keys toward a character to which a bot is tied | - | - | whole. Only a function for Blueprints sets that character, and our docs found no call of it |
| `14103ab60` | `4db14dc8c302` | shows the laser of a bot | - | - | whole. It only gives places and colour to a particle effect |
| `1410422c0` | `8c32b14619b4` | turns a speed along the slope of a floor | - | `ground.rs`: `flattened` | in part: 64 bits instead of 32 |
| `14104a5e0` | `97a3227569fd` | finds a recording by its name, or loads it from its own file | - | - | whole. Only a command, a Blueprint function and widgets ask for it; scenarios bring their own recordings |
| `14104e460` | `9536446ce77f` | head and body of the box that everything hits | - | `Shells::limbs` | whole |
| `14104e5c0` | `779a468683de` | shapes that only projectiles hit, by type and head | - | `Shells::limbs` | whole |
| `1410531d0` | `4e4fbe912e37` | copies the names of the abilities of a character | - | `play/abilities.rs`: `skills_of` | whole |
| `141053eb0` | `54576ec10849` | tells all abilities of a character that its weapon begins to shoot | - | `Figure::pull_trigger` | whole |
| `141073c70` | `12574ed4eefa` | puts the movement of a profile into a character again | - | - | whole. Both callers do nothing while a run is played (`1411f16d0`) |
| `14107f820` | `50eb097251a2` | the controller of a character, if it is a player | - | `Holder::is_player` | whole |
| `1410851c0` | `ee2877e57df9` | turns the view of a player up by a kick | - | `Arena::jolt`, `Hands::jolt` | in part: ours has no limit of 1e-8, and works with 64 bits without the scale |
| `141085360` | `38f0e501d12b` | turns the view of a player to the right by a kick | - | `Arena::jolt`, `Hands::jolt` | in part: ours has no limit of 1e-8, and works with 64 bits without the scale |
| `14108ecc0` | `8a86a494e69a` | plays the sound of a hit | - | - | whole. It only plays a sound and notes when; `BlockHitSounds` stops it |
| `14109d300` | `dc495fd2e33b` | adds an object to the list of its class, in the last freed place first | - | - | whole |
| `1410a01f0` | `133fd64e85de` | begins to count the time of a run for statistics | - | - | whole. It only counts, but its timer lies in the shared heap, which our docs name as a limit |
| `1410a19d0` | `cfe01190b8eb` | finds the state of a key in the input of the player | - | - | whole. Only input devices; ours gets what the player does directly |
| `1410dfd60` | `312371ecc8dd` | asks the server for the number of a leaderboard | - | - | whole. It only makes a request (`GetLeaderboardIdAsync`) |
| `1411168a0` | `0c5a542a5a18` | reads the version of an old map before its second dot | - | `map/reflex.rs`: `release` | in part: 64 bits instead of 32, and no hexadecimal numbers |
| `1411322d0` | `780a6b7998d4` | makes the usual entry for the sensitivity of another game | - | - | whole. Only names and formulas of the settings for the mouse |
| `141162090` | `1828be1d7a86` | moves the settings of a scenario to another place in memory | - | - | whole. It changes no value |
| `141162690` | `7f6a3349b949` | copies the settings of a scenario | - | - | whole. It changes no value |
| `141168ef0` | `9c812c9cdb3c` | finds a dodge profile by name, or loads its file in the editor | - | `plain.rs`: `find` | whole for a run. The conversion prefers equal letters (`file/profiles.rs`), the game takes the first one |
| `14116c430` | `a2d4a0c2b3bf` | finds a weapon by name, or loads its file in the editor | - | `plain.rs`: `section` | whole for a run. The conversion prefers equal letters (`file/profiles.rs`), the game takes the first one |
| `1411769f0` | `043059ef49db` | moves the settings of a scenario into a new one | - | - | whole. It changes no value |
| `141185150` | `7b9eaa7e6261` | takes a shot from the magazine of some weapons in old scenarios | - | `play/weapons.rs`: `magazine` | whole |
| `14119d580` | `13b2be705395` | reads how a bot follows waypoints | - | `controller.rs`: `known` | whole for a run. The conversion follows for unknown words that begin with follow (`path/read.rs`) |
| `14119da00` | `eff4ccfcec77` | reads the type of a shape | - | `play/roles.rs`: `shape_of` | whole for a run. The conversion minds capitals (`body/read.rs`, `common/rise.rs`) |
| `14119f640` | `0fdc1322441a` | reads how a bot answers the strafes of its target | - | `controller.rs`: `known` | whole |
| `14119faf0` | `6de190394aee` | reads how a weapon shoots, and what bursts of old files are | - | `play/weapons.rs`: `category` | whole for a run. The conversion does not take unknown words and bursts as automatic (`weapon/read.rs`, `weapon/hits.rs`) |
| `1411a01a0` | `f148ac374594` | reads whether a weapon shoots rays, projectiles or nothing | - | `play/weapons.rs`: `kind` | whole |
| `1411a0470` | `ed4122a8d822` | reads a number if the setting is there | - | `plain.rs`: `number`, `weapons.rs`: `number_of` | whole |
| `1411a04f0` | `6a158a9605e1` | reads a list of numbers | - | `plain.rs`: `list`, `number` | whole |
| `1411a0c60` | `814e8220f7a6` | reads the kick of each shot of a row | - | `play/weapons.rs`: `list` | in part: the usual list for a weapon without the first entry is not compared |
| `1411a1180` | `6619bbae2829` | reads four numbers of a spread, or takes the usual ones | - | `plain.rs`: `spread` | whole |
| `1411a1420` | `7361dcdea9a5` | splits a list of names and fills it up behind | - | `controller.rs`: `parts`, `weapons.rs`: `names` | whole |
| `1411a15d0` | `c95d2c7fdfe1` | reads a vector | - | `plain.rs`: `vector` | whole |
| `1411a51a0` | `2212eac57767` | reads when a bot uses an ability | - | `play/abilities.rs`: `settings` | whole |
| `1411a7500` | `0be12688aad1` | reads a bot | - | `controller.rs`, `play/abilities.rs`: `tries`, `play/roles.rs` | whole |
| `1411b1bd0` | `afd83e39c6d2` | reads a melee ability | - | `play/abilities.rs`: `strike`, `settings` | whole |
| `1411b4010` | `c29221a1a1fb` | reads an ability that leads back | - | `play/abilities.rs`: `recall`, `settings` | whole |
| `1411b4c40` | `4433377ae3ca` | reads the first lines of a scenario | - | `file/header.rs`, `Crew::read` | in part: the challenge settings that `141183980` reads for it are not compared here |
| `1411b6170` | `6fba74b3c86b` | reads all profiles of a scenario by their kinds | - | `file/kinds.rs`, `Profiles` | in part: how the parser finds the kind of a section is not compared here |
| `1411b9f00` | `a7ea78a11477` | reads a sprint | - | `play/abilities.rs`: `sprint`, `settings` | whole |
| `1411bae50` | `4695e5cfa8aa` | reads an ability that shoots | - | `play/abilities.rs`: `shoot`, `settings` | whole |
| `1411dc9a0` | `9f90b0252e42` | collects all parts of a thing in their order, of the engine | - | - | whole |
| `1411dcbc0` | `9f1012078850` | collects all parts of a thing that are of one class | - | - | whole |
| `1411eed50` | `baecdf05e1a6` | finds the profile of a character by its name in the scenario | - | `plain.rs`: `section` | in part: an empty name finds a profile without a name in the game, but nothing in ours |
| `141301610` | `27f45eb5f450` | shows the mark for a hit | - | - | whole. It only starts a timeline of the widget; `BlockHitMarkers` stops it |
| `141307110` | `de5e3ab39256` | whether somebody is signed up for an event, of the engine | - | - | whole. It only looks at an object and a name |
| `14134ae60` | `f0f8972cbc1f` | works out the sensitivity of the mouse from a formula | - | - | whole. Only settings of the player for the mouse; ours gets angles |
| `14134b3f0` | `c74e611dc374` | finds the formula for the sensitivity by the name of a game | - | - | whole. Only settings of the player for the mouse |
| `14136ae40` | `09ad5cf50963` | sets size and speed of the bots in free play | - | - | whole. It does nothing while a challenge is there (`1411dedc0`) |
| `1413ad710` | `d0d44d780c34` | the class of the part that thinks for bots | - | - | whole. It only returns a class |
| `141401f20` | `adf875065b3d` | lets go of the key for jumping | - | `Figure::stun`, `pilot.json`: `jump_key` | whole |
| `1414241d0` | `f2736515dc4d` | the class of what keeps the recordings | - | - | whole. It only returns a class |
| `14148df50` | `887f37c1c608` | makes a mark for work on several threads, of the engine | - | - | whole. Only memory for threads |
| `14148faf0` | `0aae25107422` | frees a mark for work on several threads, of the engine | - | - | whole. Only memory for threads |
| `14149c9c0` | `5debfd26de6d` | splits a text at a separator, with or without empty parts | - | `Route::along`, `controller.rs`: `parts` | whole |
| `14149e860` | `1226be27aab7` | whether a text begins with another one | - | - | whole. Only a tool for texts that changes nothing |
| `1414afd90` | `1dcf6e5a0cb6` | writes a line for a debugger | - | - | whole. It only calls `OutputDebugString` |
| `1414d3220` | `c3367b6dc945` | what belongs to a thread, made at its first use | - | - | whole. Only memory for threads |
| `1414d7ee0` | `06682172d83b` | makes a list with entries of 48 bytes larger | - | - | whole. Only memory |
| `1414d7f80` | `4e909cddcd65` | gives a list with entries of 48 bytes a size | - | - | whole. Only memory |
| `1414e37f0` | `c374a272f1c1` | makes a list with entries of 40 bytes larger | - | - | whole. Only memory |
| `141185450` | `65f0f895d549` | reads the four numbers of a spread, which are all 0 if there are fewer | - | `play/plain.rs`: `spread` | whole |
| `141172a00` | `1f177f0a690b` | reads all bots of a scenario into a list | - | `Crew::read` | whole |
| `141172bf0` | `8f8b4f1a2d40` | reads all weapons of a scenario into a list | - | `Crew::read` | whole |

### Small steps of these functions

They are a few lines long and belong to the function that calls them, whose line above says how much of both AimPort follows.

| Address | Fingerprint | What it does | How to find it | Read |
|---|---|---|---|---|
| `140f0a7e0` | `a74d2971e436` | reads, sets or passes on something for that one | called by `14267c1d0` | as there |
| `140f20be0` | `4a973c098a93` | reads, sets or passes on something for that one | called by `1417bc430` | as there |
| `140f2e880` | `833e12f6e16f` | reads, sets or passes on something for that one | called by `142645b10` | as there |
| `140f9f870` | `dd4263a9a718` | reads, sets or passes on something for that one | called by `14134ae60` | as there |
| `140fa41a0` | `d93f8631c793` | reads, sets or passes on something for that one | called by `142e731e0` | as there |
| `14102cbe0` | `051fb599faa8` | whether a recording is there to play | called by `14106d320` | as there |
| `141035c30` | `503e53fd2d29` | reads, sets or passes on something for that one | called by `14106bbf0` | as there |
| `141037720` | `44b4f984aa5f` | reads, sets or passes on something for that one | called by `14106d320` | as there |
| `141045850` | `8cb197ca57c6` | reads, sets or passes on something for that one | called by `14106e900` | as there |
| `141045bb0` | `09214446d266` | sets a lower and an upper end, whichever is larger | called by `1410717e0` | as there |
| `141047530` | `a7f27abbabc9` | reads, sets or passes on something for that one | called by `141043100` | as there |
| `1410475c0` | `ea4c0c1e4195` | reads, sets or passes on something for that one | called by `14102ff10` | as there |
| `1410475f0` | `be1fb2f67cc0` | reads, sets or passes on something for that one | called by `14102ff10` | as there |
| `141048050` | `28d75fad8be9` | reads, sets or passes on something for that one | called by `14106d320` | as there |
| `141049900` | `d8e1e700a12e` | whether the step of a recording that plays has a mark | called by `14106df80` | as there |
| `1410532a0` | `9e62ad72556d` | reads, sets or passes on something for that one | called by `141048c90` | as there |
| `141054ad0` | `8541998ee840` | reads, sets or passes on something for that one | called by `141040b40` | as there |
| `141054e80` | `8277637bddd1` | gives charges back, up to the most | called by `1410532f0` | as there |
| `141055750` | `fd49729b8fc6` | reads, sets or passes on something for that one | called by `14106fa10` | as there |
| `141066220` | `4c9f3d9b6f8a` | reads, sets or passes on something for that one | called by `14125aef0` | as there |
| `141068030` | `a02cb1438d8b` | reads, sets or passes on something for that one | called by `14113bfe0` | as there |
| `1410696f0` | `9cc1cb45853b` | the speed of the time, 1 if it is not above 0 | called by `141075b90` | as there |
| `141069730` | `6b8bb038f84b` | reads, sets or passes on something for that one | called by `141134b70` | as there |
| `141069960` | `a9c4a6eeeeee` | reads, sets or passes on something for that one | called by `141039790` | as there |
| `141069c40` | `e44d3b628101` | reads, sets or passes on something for that one | called by `14106c810` | as there |
| `14106e7c0` | `dd02bad7ccfb` | reads, sets or passes on something for that one | called by `141037730` | as there |
| `141070fe0` | `d4d5f4a20328` | reads, sets or passes on something for that one | called by `1411f4b40` | as there |
| `141071060` | `70da292ef9c2` | reads, sets or passes on something for that one | called by `1410402a0` | as there |
| `141071070` | `c45265d0b09e` | reads, sets or passes on something for that one | called by `1410402a0` | as there |
| `141071f60` | `1414e681d` | reads, sets or passes on something for that one | called by `14125aef0` | as there |
| `141071f80` | `703679b592eb` | reads, sets or passes on something for that one | called by `141048c90` | as there |
| `141071fa0` | `0d64c21ee977` | reads, sets or passes on something for that one | called by `141093290` | as there |
| `141071fb0` | `449e25c9fce9` | reads, sets or passes on something for that one | called by `141093290` | as there |
| `141071fc0` | `6048d6528135` | reads, sets or passes on something for that one | called by `1410910f0` | as there |
| `141072120` | `f4cdc014621d` | reads, sets or passes on something for that one | called by `141048c90` | as there |
| `141072140` | `f5f8e4e94f1a` | reads, sets or passes on something for that one | called by `1410803f0` | as there |
| `141073c50` | `54761b9da6a3` | reads, sets or passes on something for that one | called by `141034450` | as there |
| `141075f80` | `5e60fa8d8cf5` | reads, sets or passes on something for that one | called by `14105d270` | as there |
| `14107f7c0` | `93f33cd98160` | reads, sets or passes on something for that one | called by `14113ba30` | as there |
| `141088210` | `3211bc6c0ca8` | reads, sets or passes on something for that one | called by `14107fef0` | as there |
| `141093a40` | `fef4e62924da` | reads, sets or passes on something for that one | called by `14107fef0` | as there |
| `141094440` | `483b8b4d23f6` | reads, sets or passes on something for that one | called by `141040d20` | as there |
| `141094450` | `51f351b86014` | reads, sets or passes on something for that one | called by `141087370` | as there |
| `1410944e0` | `45ec6cb5808f` | reads, sets or passes on something for that one | called by `1410402a0` | as there |
| `141094610` | `32eb86336fa5` | reads, sets or passes on something for that one | called by `141077e00` | as there |
| `141098750` | `24a57cf828a5` | reads, sets or passes on something for that one | called by `141231b50` | as there |
| `14109fef0` | `002b98ec1047` | reads, sets or passes on something for that one | called by `14109f560` | as there |
| `1410a01e0` | `4a4404338871` | reads, sets or passes on something for that one | called by `141070480` | as there |
| `1410a1070` | `7720c15b476e` | a delay as a part of a time | called by `14113b4e0` | as there |
| `1410a2be0` | `6a91ffb6c153` | turns towards an angle by a step, the short way | called by `141028d70` | as there |
| `1410a6380` | `f612c45ce405` | whether two characters are on the same side | called by `141077570` | as there |
| `141135d10` | `5e87a0c18afe` | reads, sets or passes on something for that one | called by `141075b90` | as there |
| `141137fe0` | `05a181d7417f` | reads, sets or passes on something for that one | called by `141138c40` | as there |
| `141138210` | `6b193cffe30c` | reads, sets or passes on something for that one | called by `141136c70` | as there |
| `141138690` | `aaaafaba4537` | reads, sets or passes on something for that one | called by `141080570` | as there |
| `141138c00` | `f897baf464b5` | raises an event of a Blueprint | called by `141080570` | as there |
| `14113e7b0` | `6572b58bfa66` | reads, sets or passes on something for that one | called by `1411f27f0` | as there |
| `1411581f0` | `eb189c047b87` | reads, sets or passes on something for that one | called by `14116a9b0` | as there |
| `141164f00` | `3f5a9936e8f6` | reads, sets or passes on something for that one | called by `1411f0d70` | as there |
| `14116a990` | `1bb30b98f30b` | reads, sets or passes on something for that one | called by `1411f27f0` | as there |
| `1411f1710` | `b066ede5d20a` | reads, sets or passes on something for that one | called by `1413a15b0` | as there |
| `141232930` | `8b59cfd1a5b3` | reads, sets or passes on something for that one | called by `14125aef0` | as there |
| `141232940` | `d4e4143cf731` | cuts a number to 0 to 1 | called by `14125aef0` | as there |
| `1412455c0` | `14a04cba6` | reads, sets or passes on something for that one | called by `14125aef0` | as there |
| `141245600` | `e319ab2e40c6` | reads, sets or passes on something for that one | called by `14125aef0` | as there |
| `141252700` | `d553a3c4179d` | reads, sets or passes on something for that one | called by `14125aef0` | as there |
| `1412a7590` | `d0e7a5eb4174` | reads, sets or passes on something for that one | called by `141131fd0` | as there |
| `1413016a0` | `a6f26b309b8d` | reads, sets or passes on something for that one | called by `141048830` | as there |
| `1413017b0` | `48c50a78a6db` | reads, sets or passes on something for that one | called by `141048830` | as there |
| `1413017e0` | `7f01addf2767` | reads, sets or passes on something for that one | called by `141048830` | as there |
| `141301810` | `c73988bedb95` | reads, sets or passes on something for that one | called by `141048830` | as there |
| `1413696e0` | `dd98703cd796` | reads, sets or passes on something for that one | called by `142f8cf50` | as there |
| `14136bcc0` | `7b4946e2cda1` | reads, sets or passes on something for that one | called by `1411ed180` | as there |
| `141373c10` | `349acdfd9b3e` | reads, sets or passes on something for that one | called by `14125aef0` | as there |
| `141383f20` | `44b4f984aa5f` | reads, sets or passes on something for that one | called by `1430453c0` | as there |
| `14139da20` | `671ff4261cb0` | reads, sets or passes on something for that one | called by `141134d70` | as there |
| `14139da60` | `742f7f8c261b` | reads, sets or passes on something for that one | called by `141137230` | as there |
| `14139daa0` | `85b6e8b9b001` | reads, sets or passes on something for that one | called by `1411375f0` | as there |
| `14139dac0` | `0a6701fd4888` | reads, sets or passes on something for that one | called by `141139150` | as there |
| `14139db00` | `d5ce704cce71` | reads, sets or passes on something for that one | called by `14113ab20` | as there |
| `14139ece0` | `5114e19ff384` | reads, sets or passes on something for that one | called by `14108aca0` | as there |
| `14139ecf0` | `73c7bc7e88f0` | reads, sets or passes on something for that one | called by `141076cc0` | as there |
| `14139ed00` | `349cc54b619e` | reads, sets or passes on something for that one | called by `141095ad0` | as there |
| `1413a7580` | `dec930da4c69` | reads, sets or passes on something for that one | called by `141231b50` | as there |
| `1413a8bd0` | `034cb2a365db` | raises an event of a Blueprint | called by `141053ff0` | as there |
| `1413a8c50` | `399cf6d08fca` | raises an event of a Blueprint | called by `141053eb0` | as there |
| `1413a8c90` | `d9da5612ce8c` | raises an event of a Blueprint | called by `1410532b0` | as there |
| `1413a8d40` | `fb6bb3dbd380` | raises an event of a Blueprint | called by `1410547d0` | as there |
| `1413adb40` | `f7f3ac1a72bb` | reads, sets or passes on something for that one | called by `1413ad710` | as there |
| `1413b50d0` | `53c7021aad36` | raises an event of a Blueprint | called by `1411f4a60` | as there |
| `141401cb0` | `cea0e9904018` | raises an event of a Blueprint | called by `141070a60` | as there |
| `141401f60` | `6bf72754d6c9` | raises an event of a Blueprint | called by `141070a60` | as there |
| `1414020b0` | `6ef9ce97de7a` | raises an event of a Blueprint | called by `1410717e0` | as there |
| `141402140` | `85fa47cb463d` | raises an event of a Blueprint | called by `14106fd70` | as there |
| `14140a340` | `74155432fb22` | raises an event of a Blueprint | called by `141136990` | as there |
| `141412b00` | `cf10d6c452ac` | raises an event of a Blueprint | called by `141138c40` | as there |
| `141412b40` | `702014413c33` | raises an event of a Blueprint | called by `141138c40` | as there |
| `141420e70` | `14cce9778` | raises an event of a Blueprint | called by `1411f0d70` | as there |
| `1414220c0` | `bf9a81959981` | raises an event of a Blueprint | called by `14107c7a0` | as there |
| `14143cdd0` | `d50305c6d9dc` | reads, sets or passes on something for that one | called by `1411f2e60` | as there |
| `141471940` | `0798fc4cb42d` | raises an event of a Blueprint | called by `1410809a0` | as there |
| `141471980` | `eeff1a9c3798` | raises an event of a Blueprint | called by `141080a30` | as there |
| `14148eac0` | `3af0d4abe885` | reads, sets or passes on something for that one | called by `143043ff0` | as there |
| `14148eba0` | `63111c3c4ae1` | reads, sets or passes on something for that one | called by `1430453c0` | as there |
| `141499ef0` | `6a5aeb606d00` | reads, sets or passes on something for that one | called by `14148f620` | as there |
| `141499f00` | `f24729d5e7e2` | reads, sets or passes on something for that one | called by `14148e1a0` | as there |
| `141499f10` | `be87d64e8fdb` | reads, sets or passes on something for that one | called by `14148e1a0` | as there |
| `14149eb70` | `b31d7a9fd1d6` | reads, sets or passes on something for that one | called by `1411b77e0` | as there |
| `14149f360` | `7084a916919b` | reads, sets or passes on something for that one | called by `1411f0d70` | as there |
| `1414a0be0` | `f4ba3d8bfc10` | reads, sets or passes on something for that one | called by `142a09d50` | as there |
| `1414b3850` | `39ec494054da` | reads, sets or passes on something for that one | called by `142c83b90` | as there |
| `1414d3910` | `b54428352776` | reads, sets or passes on something for that one | called by `14148f970` | as there |
| `1414d3a00` | `8b97bfb0cea3` | reads, sets or passes on something for that one | called by `142d51b00` | as there |
| `1414d5660` | `dc4cae6505e9` | reads, sets or passes on something for that one | called by `1433ca4f0` | as there |
| `1414d5b90` | `885b2a7fe073` | reads, sets or passes on something for that one | called by `1414e37f0` | as there |

### Functions of KovaaKs that do not affect play

Functions of the list above call these. Two readers have looked at each, at its texts, what it calls and what it sets, but not at every line.

| Address | What they do | Why they do not matter |
|---|---|---|
| `141162dc0`, `141082830`, `14105f3f0`, `14115d850`, `1411618e0`, `141083970`, `14149adf0`, `14112f910`, `1411f1770`, `14115c630`, `141174e60`, `14135bb90`, `14115be70`, `141024d50`, `141176580`, `14107d8f0`, `141156f00`, `141308920`, `14149c6c0`, `141175270`, `141025140`, `141161340`, `141161610`, `1411572e0`, `14111af90`, `141023010`, `1410232c0`, `14103be30`, `14103d260`, `141080ca0`, `1410572e0`, `14149bc60`, `141025420`, `141026360`, `141177090`, `1410e92f0`, `14115e030`, `14115ccb0`, `14103a400`, `14115c3f0`, `14148ff90`, `14119c310`, `14115fcb0`, `14105a2b0`, `141022d70`, `141083770`, `141023570`, `141293870`, `141026170`, `14103c290`, `1410560e0`, `141050400`, `141163cd0`, `1411d0710`, `141160c00`, `141160670`, `141162bf0`, `1412336d0`, `141116a80`, `14108a280`, `141132510`, `14119e9e0`, `141160060`, `141249eb0`, `14107c400`, `1410a6550`, `1412936c0`, `141069420`, `140fb6840`, `14115fed0`, `1411d08f0`, `1411d0580`, `140fbadd0`, `141158060`, `1411a0ff0`, `14149cdb0`, `14115c270`, `14133b2a0`, `14115fa20`, `1411604f0`, `1411323a0`, `1411602e0`, `14124c290`, `141252830`, `14102e350`, `14109e690`, `1410a45a0`, `141025f40`, `141177320`, `141160970`, `14107dc70`, `141160ac0`, `1411ce920`, `14105b350`, `141238970`, `1411ce7f0`, `141222c50`, `141238e60`, `141160840`, `14111a350`, `141104610`, `140fbf580`, `1411872e0`, `141025d90`, `141222fc0`, `14111a240`, `141233ce0`, `14102b630`, `1413152c0`, `141046340`, `14102e4c0`, `14104c000`, `14104fe30`, `141172860`, `14111b440`, `14149bae0`, `1411a1210`, `141012a30`, `141060220`, `1410a7520`, `1411efac0`, `14109ecf0`, `141024af0`, `141024bc0`, `141172380`, `14108e680`, `141160210`, `1410600d0`, `14115f950`, `14104bbb0`, `1411cea60`, `14149b590`, `141222f00`, `1412a75d0`, `14123bd60`, `14105d1b0`, `1411e8450`, `141464880`, `141161fd0`, `14120a1b0`, `1413fdcf0`, `1413fc710`, `141454210`, `1413ee3f0`, `1414700f0`, `141408c90`, `1413b7590`, `1413b7420`, `1413bac70`, `1413b7120`, `1413be3b0`, `1413be0c0`, `1413b7060`, `1413a87f0`, `141451970`, `1413cfe70`, `141422300`, `14143c820`, `1413e04f0`, `141421220`, `141414510`, `141411a30`, `141421c50`, `141474220`, `141409db0`, `1413f3130`, `1414514f0`, `14140c4e0`, `141458e40`, `1413e4910`, `14140f6f0`, `1413fc170`, `1413fc9e0`, `14140fb70`, `141460ad0`, `141418d00`, `141409520`, `141409270`, `14145f5e0`, `14145ef40`, `141464680`, `141446720`, `14144ab10`, `141077b40`, `141014c00`, `14102e2a0`, `14108bd10`, `141131f20`, `14113ef90`, `141220980`, `1411e8510`, `141389950`, `141421ba0`, `141437510`, `1413ac940`, `141252d90`, `14109f460`, `1412395a0`, `141222e50`, `1411f6cb0`, `1410112b0`, `141172950`, `14142fbe0`, `1410a7130`, `141054dd0`, `14149b450`, `1410a7380`, `141136650`, `1412c2110`, `14136a9d0`, `14105b640`, `141157f20`, `1413bae60`, `14149b4f0`, `1411e1c80`, `1411e5e50`, `1410a6700`, `140f271a0`, `141116040`, `14140a2b0`, `14149e7d0`, `1410a8160`, `14111ae60`, `14149c460`, `1411eecc0`, `14107ce50`, `14113e5d0`, `1410a6a20`, `1411764f0`, `1410a7420`, `1412c5ac0`, `141401ff0`, `141349f40`, `141409f80`, `14115cf10`, `141464600`, `141047540`, `14134f540`, `14107cdd0`, `1413bad60`, `141157260`, `14104e9d0`, `1414b3240`, `1414b31c0`, `1410601a0`, `141114140`, `1411727f0`, `141172780`, `14111aef0`, `1410a71e0`, `1413baf70`, `1413baf00`, `1413bb780`, `1413bb710`, `1413bb6a0`, `14108d2c0`, `1413bb130`, `1413bb0c0`, `1413bb050`, `1413bafe0`, `1413bb390`, `1413bb320`, `1413bb630`, `1413bb5c0`, `1413bb550`, `1413bb4e0`, `1413bb470`, `1413bb400`, `1413bb1a0`, `1410a7740`, `1410a6c00`, `1413bb7f0`, `14112cb40`, `141369ff0`, `1410a7250`, `14109c640`, `1410a72c0`, `140fbab00`, `141252740`, `1413070b0`, `1413b8860`, `1413bedd0`, `141070050`, `14103bde0`, `141464a30`, `1414649e0`, `14134f4f0`, `14104fb90`, `14105d110`, `14105d160`, `14105d0c0`, `141401d40`, `1414020f0`, `141412900`, `141157740`, `141401fa0`, `14107f7d0`, `141401cf0`, `141401dd0`, `1411188b0`, `141069890`, `1411358a0`, `1410760a0`, `141065ff0`, `141076050`, `141060300`, `141401c00`, `141401d90`, `141401e20`, `141401ee0`, `141401e60`, `141401ea0`, `1414021b0`, `14140a3c0`, `14140a380`, `141412950`, `14145f140`, `141172450`, `140f3aeb0`, `140f3b3e0`, `141025800`, `141049f90`, `14104a220`, `141083330`, `141175810`, `141175aa0`, `1411762d0`, `1411763b0`, `141176960`, `141176d40`, `141176df0`, `141176ef0`, `1411c7900`, `141424290`, `1414b33c0`, `141175560`, `140fbb4c0`, `141055450`, `1413a8cd0`, `1413e48e0`, `1414128c0`, `14143e230`, `141499f20`, `14149a590`, `14149f060`, `14149f400`, `1414d5700` | helpers for lists, texts, memory, files, classes and events of Blueprints | they only do what their caller asks for |
| `14117d2c0`, `14118a5b0`, `14119c540`, `141180dd0`, `1411c4cf0`, `1411dab80`, `1411c6c20`, `141186790`, `1411cef50`, `1410a50a0`, `1411c4760`, `1411cf890`, `14149e590`, `1411cf670` | write settings into a text | they turn numbers into text (`14149e590`, `14149b590`) and change nothing |
| `14123ff60`, `141234b30`, `14124e420`, `141236550`, `14125a440`, `141259d20`, `14123faa0`, `141234720`, `14124d550`, `141239a40`, `141239650`, `1412529a0`, `141377bd0`, `141270410`, `14125ab20`, `14126f3a0`, `141270860`, `14125a200`, `141259ae0`, `141239170`, `14124a9d0`, `141254150`, `14123def0`, `1412393a0`, `14123c560`, `14123be30`, `14123e500`, `141233ae0`, `14123d490`, `14123d9b0`, `141259910`, `14124dd60`, `1412497e0`, `14124dc00`, `14125c4e0`, `141465180`, `14124df10`, `141270340`, `14125fe20`, `14139f2e0`, `141376fa0`, `1413a6fc0`, `1412543c0`, `14113e7e0`, `14113e560`, `141250190`, `141254360`, `141252cc0`, `141098a60`, `14124d500`, `141254100`, `1412399f0`, `141282260` | the sessions of the flick trainer and its exercises | only `141242f30` and `14123f4e0` begin these, which no scenario does |
| `141046cd0`, `1410473c0`, `141048370` | the tool with which the user records movement | it does not work in a run |
| `140f96980`, `140f96ad0`, `140f9f4f0`, `140fa0cc0`, `141349eb0` | work out the sensitivity of the mouse by the formula of some game | ours gets the angles of the view and not the way of the mouse |
| `14109cb60` | end a duel after 240 s | no scenario begins a duel |
| `1411ed470`, `1411ef020`, `1410a7ab0`, `141152e60`, `1411ee3b0`, `1410a7ff0`, `1411ed720`, `1411695a0`, `1411ec010`, `1411ec860` | load a scenario, and tell the menus about it | the run begins after that, with what they have read |
| `14129b0b0`, `141177470`, `141058fa0`, `141181ce0`, `1410925e0`, `141079900`, `141096910`, `14108f9c0`, `141303870`, `1410864e0`, `1411f20e0`, `141086c30`, `141068180`, `141153000`, `141154a00`, `1411481d0`, `14127fd10`, `14105cb90`, `141112d30`, `141146980`, `1412294a0`, `14105c3b0`, `14101ea30`, `141300750`, `14105bed0`, `1410568e0`, `14129ae70`, `141301fe0`, `141094210`, `1411673f0`, `141014880`, `141298340`, `141300530`, `14105c1b0`, `1410793e0`, `141092170`, `14108c920`, `141077bf0`, `14104e010`, `14104e860`, `141301b70`, `141412990`, `1412140f0`, `1413bb930`, `1413a0f60`, `1411480b0`, `1411dcf20`, `141302340`, `141300030`, `1414ba8f0`, `141131d90`, `14105bb10`, `141013360`, `1411f64a0`, `141302220`, `14105ba30`, `14105b950`, `14105b870`, `141137ec0`, `141057050`, `14105ada0`, `141011180`, `14136c400`, `14136c4c0`, `1414d5ad0`, `14136c580`, `141029b00`, `14135ca20`, `14139ec30`, `1411f4fc0`, `14105b6e0`, `1411de8f0`, `14108d4b0`, `1411380f0`, `1410351d0`, `141035310`, `141035270`, `141093d50`, `141131b40`, `141129b00`, `141050f00`, `14107a400`, `141304460`, `141229ce0`, `14100fcf0`, `141084980`, `1413016d0`, `141350450`, `1414b2880`, `14105cb10`, `141013470`, `141035430`, `1411ce770`, `1410353b0`, `1411f3ad0`, `1410a0120`, `1410dec40`, `14115a100`, `14148ead0`, `1414bd490`, `1410630a0`, `141174cd0`, `1410558b0`, `1411ead10`, `1411ceb20`, `1414edd60`, `141055a10`, `141139520`, `1411ceb80`, `14108d270`, `1414d5d00`, `1410517f0`, `1410624c0`, `141177040`, `1411374f0`, `1410554c0`, `141055470`, `1411294e0`, `141352b80`, `141352b30`, `141070440`, `141134b30`, `1411294a0`, `1414d5a90` | pictures, sounds, menus and statistics | nothing that plays reads what they set |

## The library for physics (both games)

Both games come with the same three files of PhysX 3: `PhysX3_x64.dll`, `PhysX3Common_x64.dll` and `PhysX3Cooking_x64.dll`, in the folder
`Engine/Binaries/ThirdParty/PhysX3/Win64/VS2015` of each. The files differ as a whole, but all of their sections with code and numbers (`.text`, `.rdata`
and `.data`) are equal to the byte. To check it after an update of a game, compare these sections of the files. Whatever is read in one of them is true
for both games, and only how the games call it can differ.

Both call it in the same way as far as it is read:

| What | KovaaKs | Aimbeast |
|---|---|---|
| way of a body against another one, with the flags 0x607 and nothing added to its size | `142e9f330` | `142ed4c10` |
| makes a hit of a way that begins in something | `142af0d30` | `142b34cd0` |
| way out if the library tells none | `142b17780` | `142b5b1c0` |
| the same with a body that is 0.25 cm and then 1.75 cm larger | `142b172b0` | `142b5acf0` |
| asks the library for the way out, and adds 10⁻⁴ cm | `142b17630` | `142b5b070` |
| whether a body reaches into another one, with the way out | `142eb3d40` | `142ee8060` |

### Shapes (`PhysX3Common_x64.dll`)

| Address | Fingerprint | What it does | In AimPort | Read |
|---|---|---|---|---|
| `180015320` | `cdbf67ee8fbd` | starts a way of a shape against another one, by the table at `18017e370` | - | only which function it calls |
| `18002efb0`, `1800c3e30` | `ba97ab27b99e`, `6b0f39c2525d` | line against a ball | `Ray::ball` | whole. The second one begins 10 cm before the ball for exact numbers, which AimPort does not need |
| `18002f150`, `1800c35b0` | `7630d7cae720`, `bcbc99f61885` | line against something with round ends | `Ray::round`, `Capsule::met` | whole |
| `18002e980`, `1800c2e30` | `a470cfd8bbbd`, `d6096eaf9166` | line against a box | `Ray::block`, `Body::cut` | whole |
| `18002f7d0` | `f3e4d4e1e9fa` | line against a convex body | `Ray::convex`, `Body::cut` | whole |
| `18003b350` | `a9063152c789` | way against a convex body | `Body::hit`, `Body::halt` | whole |
| `18004beb0` | `2982bc317dc3` | way against a box, and the way out if it begins there | `Body::hit`, `Body::exit` | whole |
| `180045720` | `cd2194cea571` | how far something round gets to a convex body | `sweep` | whole |
| `1800534d0` | `d8184e62b65b` | the same for a box | `sweep` | whole |
| `18003ffc0` | `20aec9c5c2c7` | distance to a convex body whose edges are round | `Core`, `Body::step_to_core`, `depths::Core::beside` | its results, and how the edges are round |
| `18004e910` | `b0ec0ec19bf6` | the same for a box | `Body::step_to_core` | its results, and how the edges are round |
| `1800a5d20` | `4935c84e9129` | way out if even the axis is inside | `Body::way_through`, `depths::Core::around` | its results |
| `1800a7080` | `a57a4116e0e1` | looks for the nearest side of the body and the axis together | `Body::way_through`, `depths::Sides::nearest` | whole, but the first of several equal ones depends on the order of the sides in the files of the game |
| `1800a6ec0` | `3f2929670af4` | the edges around the sides that a new corner sees | `depths::Sides::rim` | whole |
| `1800a7be0` | `b4b058006316` | makes a side and lets it wait for its turn | `depths::Sides::side` | whole |
| `1800a6da0` | `fa6f37a32be5` | the direction and distance of a side, and whether it counts | `depths::Sides::side` | whole |
| `1800a7b30` | `254001d94d7d` | begins with three corners | `depths::Sides::begin_with_triangle` | whole |
| `1800a79e0` | `f5b1a9db35c5` | begins with two corners | `depths::Sides::begin_with_line` | whole |
| `1800a78f0` | `8b8cd4fdaf30` | begins with one corner | `depths::Sides::begin_with_corner` | whole |
| `1800a7d30` | `4bd2b1563f5e` | the way out by a side | `depths::Core::way_out` | the places on both bodies are missing |
| `1800a8040` | `9583227c97d3` | the nearest place between three or four corners, for the whole body | `depths::Simplex::nearest` | whole |
| `1800a8900` | `12a3f9d45dee` | the same for the body without its round edges, with the numbers of the corners | `depths::Simplex::nearest` | whole |
| `1800a9250` | `654fb1efb446` | the nearest place on the four sides between four corners | `depths::Simplex::in_solid` | the parts for the first two sides line by line. The others were taken as the same with other corners, which the comparison in C-114 agrees with |
| `180028610` | `21edebf27f40` | the farthest corner in a direction | `depths::Core::farthest` | the way from neighbour to neighbour is missing |
| `18003acd0`, `180038d10` | `fbfcf8632d7d`, `d188b0e3a9ba` | way of something round against a ball, and the way out if it begins there: the place is always on the surface | `Blast::body` | whole |
| `18003b170`, `180038f60` | `533eedc4fd99`, `97eb96e2f643` | the same against a capsule, and the way up if the middles of both are at the same place | `Blast::body`, `Capsule::stop` | whole |
| `180101720` | `d1eaecbbcaaa` | way against triangles in one kind of tree | `Body::graze` | not the order of the tree |
| `1800fb9f0` | `77c9575be45c` | the same in the other kind | `Body::graze` | not the order of the tree |
| `18010ebd0` | `e58cd1baf876` | way against one triangle, and which of several counts | `Body::graze`, `is_before` | whole |
| `180156000` | `5f60b16f3f8c` | way of a capsule against a triangle | `sweep`, `Side::place` | whole |
| `180112500` | `23467eba1b32` | way of a ball against a triangle. One that looks along the way does not count, also without a way | `sweep`, `Blast::seen` | whole |
| `18015b4c0` | `d7dec1e98ddd` | place and direction at the end of such a way | `sweep` | whole |
| `1800a5550` | `a2d088c64241` | which place of a triangle is the nearest to a line between two others | `places::nearest_place` | whole |
| `1800a3b70` | `7aeb312e91f1` | the same for its edges | `places::on_edge` | whole |
| `18010f090` | `0c473971afb1` | a way that begins in triangles | `Body::graze` | whole |
| `180033880` | `badacec97801` | pushes a capsule out of triangles, up to four times | `Body::push_out` | whole |
| `18012d750` | `0fc9285900ae` | distance and direction of one push | `touch` | whole |
| `18012c4a0` | `7637af50c961` | its distance at the round ends | `far_ahead`, `is_on` | whole |
| `18012caa0` | `57797b273595` | its distance at the edges | `far_across` | whole |
| `180030350` | `0cca374efcee` | line against triangles | `Body::cross` | whole |
| `180100db0` | `afb907135d86` | the same for one kind of mesh, which the brushes have | `Body::cross` | which numbers it hands on |
| `180103c40` | `f6f60985533b` | goes through the triangles of that | `Body::cross` | which numbers it hands on |
| `180109820` | `9229eef475b3` | tests a line against one triangle | `Body::cross` | the test at its edges |
| `1800ed050` | `f0c9fff2775d` | a line against the other kind of mesh | `Body::cross` | which numbers it hands on |
| `1800ef630` | `1240d2878658` | the test against one of its triangles | `Body::cross` | whole |
| `18015ac80` | `fb78a14dd499` | way of a ball against triangles. It leaves out those without an area | `Body::graze` | whole |
| `1800c1d40` | `2fe1d2147595` | whether a capsule touches a triangle | `Body::graze` | whole |
| `18009d810` | `1c63fb81dd51` | loads a convex body | `shapes::hull` | whole |
| `18009dc20` | `7981f48c6f2e` | the volume and the middle of a convex body, as they were loaded | `shapes::middle`, `Cloth::core` | whole |
| `18009ddd0` | `31700d9fb4c0` | loads its corners and sides | `shapes::hull` | whole |
| `18009c910` | `cc7b8effdd77` | loads what those with many corners have besides | `shapes::skip_mass` | whole |
| `1800192a0` | `fc2afd446ecb` | loads triangles | `shapes::net` | whole |
| `18010ccc0` | `80e20d776f5d` | loads their tree | `shapes::pages` | whole |
| `18010e760` | `1b1fc1a697eb` | goes through that for a line | `shapes::walks` | in which order |
| `18010e390` | `0e8c774e89f6` | goes through it for something round on a way | `shapes::walks` | in which order |
| `18010d830` | `e6e36140310a` | goes through it for a box along the axes | `shapes::walks` | in which order |
| `18010da10` | `6f5d762f68ce` | goes through it for a turned box | `shapes::walks` | in which order |
| `1801037c0` | `c419dd368a5c` | asks for the triangles on a way. A way of no length asks as something does that stays where it is | `Body::graze` | whole |
| `180015860` | `f3f2b37d49fb` | way out of a shape without a way before, by the table at `18017e020` | - | only which function it calls |
| `180024070` | `41c7f9f2731d` | that of a capsule out of a box | `Body::way_out`, `nearest_side` for a ball | whole |
| `1800228b0` | `16e81f780436` | the same if even its axis is inside | `Body::way_through` | whole |
| `180024560` | `f2d64b581369` | that of a capsule out of a convex body | `Body::way_out`, `Body::way_apart` | whole |
| `180024fc0` | `19d4432965fb` | that of a capsule out of triangles | `squeezed`, `Frame::line` | whole |
| `18007e620` | `2d2f1c98a290` | touches of a capsule and triangles | `squeezed`, `Frame::line`, `Frame::turned` | whole |
| `180080e80` | `44807f5ce7a1` | touches of a capsule and one triangle | `Triangle::pushes`, `Triangle::way` | whole |
| `180094110` | `e33c423bb3ef` | whether the nearest place is at an edge that sticks out | `away`, `Triangle::is_flat_at` | whole |
| `18007f460` | `6590dda18309` | direction if the axis goes through the triangle | `Triangle::across` | whole |
| `18007f9c0` | `d56803bbb489` | places at edges in front of the axis | `Triangle::beside` | whole |
| `18007fd80` | `cd2fe729fca2` | places at edges behind it | `Triangle::beside` | whole |
| `180080150` | `61386202abe5` | places at the round ends | `Triangle::before` | whole |
| `180027b90` | `87d064f5abf2` | one way out of all places | `joined` | whole |
| `180140250` | `5b41f2d5909a` | looks for the direction in which a capsule and a convex body are the least far in each other, if none has them apart | `Body::way_apart` | whole |
| `18013eb90` | `9f33ba78eb8a` | the same, and turns the direction like the body | `Body::way_apart` | whole |
| `180026960` | `36c641ed6557` | way out of a ball out of a box | `nearest_side` | whole |
| `180027060` | `086fdf8f9077` | that of a ball out of a convex body | `nearest_side` | whole |
| `180024300` | `e11320fd928c` | that of two capsules | `way_past` | whole |
| `180026f10` | `d58a3598f2aa` | that of a ball and a capsule | `way_past` | whole |
| `18001f490` | `c659c49720bc` | that of two balls | `way_past` | whole |
| `1800275b0` | `aeb175562571` | way out of a ball out of triangles | `rolled` | whole |
| `1800936c0` | `fa4c936157e1` | the nearest place of a triangle to a ball | `Triangle::rolled` | whole |
| `180092cb0` | `d294036ed8f5` | pushes of the triangles that a ball touches | `rolled`, `Touched` | whole |
| `1800c2900` | `67a783d78fdf` | where two edges cross in a direction | `meeting` | whole |
| `180080640` | `4051524b21b7` | how deep a capsule is in a triangle along a direction | `Triangle::depth` | whole |
| `180080c60` | `c3443395cf09` | stretches a triangle for the touches of a capsule. If that mirrors it, two corners change places, but the marks of its edges stay | `Triangle::stretched` | whole |
| `180007ba0` | `07ddf5067d9c` | makes a place and a turn of a line | `Frame::line` | whole |
| `1800a3ee0` | `e73f3c64771e` | the least distance of a line and a triangle, and where that is | `Triangle::nearest`, `Crossing` | whole |
| `1800a36c0` | `f2f9ff747234` | the same for two lines | `Line::to` | whole |
| `1800a2ec0` | `a233a4c18f07` | the same for two lines by their middles and half lengths | `apart`, `side_by_side`, `askew` | whole |
| `1800a12d0` | `e137c89e52bc` | the place of a triangle that is the nearest to another place | `nearest_place` | whole |
| `180092750` | `0eb66b3e786f` | the same, and whether that is a corner or on an edge | `nearest_place` | whole |
| `180093460` | `d8e4aafe8153` | stretches a triangle for a ball. If that mirrors it, two corners change places, but not their numbers | `Triangle::rolled` | whole |
| `180092360` | `864155ec4b8c` | sorts the triangles that a ball touches by their distance | `sort` | whole |
| `180092180` | `e9c4158f06c7` | the same for up to five | `sort` | whole |
| `18010a5a0` | `fdb4726e4ad5` | tells whether a capsule touches triangles | `is_touching` | whole |
| `1800c1d40` | `2fe1d2147595` | the same for one triangle | `Triangle::is_touched`, `shortest` | whole |
| `18010a530` | `5c911ae55437` | tells whether a ball touches triangles | `is_rolling` | whole. The library reckons the distance in other steps (`1800a17e0`), which gave the same answer at 64,000 places |
| `180100db0` | `afb907135d86` | a line against triangles | `first_met`, `Frame::own_line` | whole |
| `180109820` | `9229eef475b3` | the same for those in one box of the tree | `Triangle::met` | whole |
| `180107e10` | `75d18e6f88e1` | where that is in the map | `Frame::shown` | whole |
| `1800ffa40` | `5e61a6691a6b` | stretches a place of a mesh | `Frame::shown` | whole |
| `18000e510` | `f84923d43f12` | the box around a turned box | `turned` | whole |

### Preparing meshes (`PhysX3Cooking_x64.dll`)

| Address | Fingerprint | What it does | In AimPort | Read |
|---|---|---|---|---|
| `18000cbe0` | `53410c72cd22` | marks the edges of triangles that stick out | `Body::shell` | whole |
| `18000e2d0` | `fb01b5257cd1` | the same for the triangles of one mesh | `Body::shell` | whole |
| `18000df60` | `4551c205150c` | takes over the triangles of a mesh, and swaps two corners of each if it is told to | `names` | whole |
| `18000dea0` | `53cad637e385` | how much larger the triangles of a mesh are for a line | `Body::shell` | whole |
| `18000c3a0` | `9b84c60c69a7` | joins corners at the same place and drops triangles without an area, but not for meshes that a map brings along | - | when it runs |
| `180004430` | `dbb75b715b96` | finds the edges of triangles by the numbers of their corners, with the three functions below | `Shell::names`, `Body::shell` | whole |
| `180004570` | `b6dabfb3ba61` | makes a list of all edges | `Shell::names`, `Body::shell` | what it makes |
| `180004a80` | `797985ab7d57` | counts the triangles at each edge | `Shell::names`, `Body::shell` | what it makes |
| `180004cd0` | `91c4fdcb11cd` | whether an edge sticks out | `Shell::names`, `Body::shell`, `is_ridge` | whole |
| `18001af30` | `29d3d5fa431d` | middle of the mass of a convex body | `centre` | whole |
| `18001b360` | `d915689945c2` | how far the nearest side of the body is from that middle | `inner_box` | whole |
| `18001b3e0` | `83f94375f35a` | the largest box around that middle that fits in, which begins with that distance and grows along the axes | `inner_box` | whole |

### All bodies of a scene (`PhysX3_x64.dll`)

| Address | Fingerprint | What it does | In AimPort | Read |
|---|---|---|---|---|
| `180037020` | `20bbad8cc834` | makes a body that never moves, and normalises its turn | `normalised` | whole |
| `18003f070` | `6e26a2b13de3` | puts such a body somewhere, and normalises its turn | `normalised` | whole |
| `180051100` | `de23fa6a1d15` | asks for a way of a shape: first the tree of the bodies that never move, and then the other | `Obstacles::next_halt`, `Solids::meet` | whole |
| `180052110` | `32159bb41048` | asks one body for it, and keeps the hit that counts | `Order::first`, `Pile::cut` | whole |
| `180050b80` | `72effc70c154` | takes touches behind the nearest hit out of the list, and fills each gap with the last one | `Pile::close` | whole |
| `1800d30e0` | `bd2dc8e32a5d` | whether something keeps a turned box and one of the tree apart | `Probe::opens` | whole |
| `1800d1cb0` | `56ee3f1d0899` | the same for a capsule that stays where it is | `Probe::opens` | whole |
| `1800d2a70` | `ffb827fcfc00` | goes through a tree for a line | `Probe::opens` | whole |
| `1800d19d0` | `80845300e569` | the same for a box without a turn | `Probe::opens` | whole |
| `1800d05d0` | `69afedbb6b0f` | which of these searches a shape takes that stays where it is | `Probe::opens` | whole |
| `1800519b0` | `a45d47d25a72` | the same for a line | `Order::first` | whole |
| `1800d2380` | `fee658c6c1b7` | goes through a tree for a way | `Order::is_before`, `Probe::opens` | whole |
| `1800d2060` | `527173ac84eb` | goes through a tree for what a ball touches | `Probe::opens` | in which order |
| `1800ce5a0` | `e46c042da44c` | makes the kind of tree that the scene wants | - | whole |
| `1800cfac0` | `ab33df4a7d37` | makes the kind that both games want | - | whole |
| `1800cfd00` | `f11254821fdd` | adds a body to that | `Order::new` | whole |
| `1800cfdd0` | `a8b0aa9ee05f` | takes a body out of it, and puts the last one in its place | - | whole |
| `1800ced50` | `17ab4e60d9b9` | adds a shape, with the box around it 1% larger | `room` | whole |
| `1800579b0` | `0838ccf783b0` | adds each shape of an object that queries can meet | `Obstacles::filled`, `Obstacles::with_meshes` | whole |
| `1800d5850` | `d2167d23796e` | the box around a shape of a body that never moves | `turned` | whole |
| `1800d5a90` | `33fae24af669` | the same for a body that can | `turned` | whole |
| `1800d11d0` | `ead179d661b4` | builds the tree at once, with 4 bodies in a group at most | `Order::new` | whole |
| `1800d4310` | `0a174f179379` | builds the groups one after another | `Order::new` | whole |
| `1800e3aa0` | `fa8254458c66` | along which axis a group is divided | `widest` | whole |
| `1800e44a0` | `a3379e4177ff` | divides a group along it | `split` | whole |
| `1800d02d0` | `154a47b3dedf` | takes over the tree that was built in steps, and adds what came later | - | whole |

## Aimbeast

Its bots and its player are Blueprints, whose functions are not listed yet. Both move with the plain movement component of the engine. The
table of that is at `14431dd40`.

### Frame, delays and timers

| Address | What it does | Used for |
|---|---|---|
| `142d5faf0` | a frame of the world: the characters with their own delays, then the delays that no character ran, then the timers, then other objects | the order in a frame |
| `142a14cf0` | `Delay`: adds a delay, unless the same one waits already | `Delay::begin` |
| `142d572c0` | lets the delays end, also those that have only just begun, but none of an object whose delays it has already looked at in the frame | called by `142d5faf0`, `Spawner::recalls`, `Doors::pass`, `Stage::end_by_kills` |
| `143065dc0`, `143079103` | takes the first timer out of the heap: the last one takes its place and moves down, and of two below it with the same time the second one counts | `Alarms::next`, and why two timers of `T_HUD` have no order |
| `142d509f0`, `142a32e60` | takes something out of the world, and ends all of its touches, which both sides hear about | `Stage::end_ball` |
| `142a405d0`, `14314c010` | first values of something in a map: it has no frame of its own (`bCanEverTick`, bit 2 of +0x32), unless its class says so | `Doors::pass` |
| `142d60613`, `142d60644` | in `142d5faf0`: the groups 5 and 6 of a frame, which come after the timers | `Stage::glide_on` |
| `142d5fe8f`, `142a15a20` | the clock of the world (+0x5a0) goes on at the begin of a frame, and `GetGameTimeInSeconds` reads that | `Stage::count_kill` |
| `14150d840` | calls a function of a Blueprint: an answer goes to the variable of the caller, and nobody clears that before | `Search` in `stage/gates.rs`, `Lots::draw` |
| `140b70a60` | `AdvancedActorTeleport` for the four ways of `SpawnCollisionHandling` | `Fitting::step` |
| `140b71430`, `140b71140` | `CustomSphereOverlapActors`, `CustomBoxOverlapActors`: all spawn points that a ball or a box touches, whose sides are as far from its middle as the numbers say | `Reach::touches` |
| `1431a2890`, `1431a2700`, `1431ab900`, `143195cc0` | multiply, power, root (0 below 0) and whole part of numbers with 32 bits | `product`, `Tally::score` |
| `142a09ad0`, `140b719c0` | sets the way in which a character moves, and `RefreshCharacterMovementComponent`, which sets the same one again and lets the game do all that a change does (`1429fede0`) | `Walker::wake`, and `Run::has_lain` for a first life |
| `142a0f4e7` | asks who leads a character before it moves: without a controller, only one with `bRunPhysicsWithNoController` does | dead bots lie still |
| `1408416d0` | takes the time of a frame off a delay in numbers of 32 bits, and ends it at 0 s or less | `Delay::pass`, `Memory::count_down`, `Fire::free`, `Doors::pass`, `Trigger::pass`, `Acts::count_down` |
| `1411cf800` | builds the spawner of the bots, which never ticks | `Spawner::recalls` |
| `1411cf9c0`, `1411d0240`, `1411cff50`, `1411cfaf0` | `AddSpawn`, which adds no point twice, `RemoveSpawn`, which puts the last one into its place, `GetRandomSpawn` and `ClearSpawnGroups` | `Stage::next_gate` |
| `1414e1270` | binds a function to a list, unless it is there already (`0x140b3e010` looks for it), so the first binding decides about the order | `Stage::bury`: a bot's own events come before the spawner |
| `14152bf10` | the step of a Blueprint that binds a function to a list (0x5C in the table at `144feb330`) | calls `1414e1270`, or `1414e12e0` for a list like that of touches |
| `1414e12e0`, `141510970` | the same for the list of touches. It adds nothing twice either (`0x140b3e010` at `141510c9b`) | `Acts::heard` |
| `14151f080` | the step of a Blueprint that does something with another object. It does nothing with one that is destroyed (`14151f13d`) | `Stage::keep`, `Stage::pool_again` |
| `140873730` | tells all of a list about an event, from the first one on and from a copy of the list, so also those that somebody takes off the list meanwhile | `Stage::grant` |
| `14152cc60`, `141512490` | an event of a Blueprint, with what goes with it | calls `140873730` |
| `142a406a0`, `142a29ca0` | tells who listens to a touch of a body, whose list is of another kind. It holds that until all are told | calls `140873730` |
| `142d572c0` | lets the delays end | called by `142d5faf0` |
| `142a18700` | `K2_SetTimerDelegate`: warns for 0 s or less, and sets the timer all the same | timers of the Blueprints |
| `143071620` | clears the old timer, and adds one only for more than 0 s. Unless the timers of this frame have run already, it only waits in a list (state 0) with its whole time instead of an end (`14307188a` to `1430718e6`) | `Timer::set`, `Memory::begin`, `Clock::begins`, called by `142a18700` |
| `143078ec0` | adds a frame of 32 bits to a clock of 64 bits, and lets the timers end that the clock has passed, each as often as it has to unless it is set anew or ended meanwhile. One that goes on is back in the heap at once (`1430793ad`), and those that were set before or meanwhile come into it after all, by their places in a list whose free places are filled first (`1430794a9` to `1430796c3`) | `Watch::pass`, `Timer::due`, `Timer::go_on`, `lasting`, `Clock::go_on`, `Stage::run_timers`, called by `142d5faf0` |
| `142d40860`, `1431a8cb0` | `RandomBoolWithWeight`: yes if the random number is not above the weight, and never without one | `weighted` in the rules, `happens` |
| `142d3d1a0`, `143199880` | `InRange_FloatFloat`, with both ends in it here | `Profiles::drawn`, `find_way` in `constants/aimbeast/bursts.json` |
| `14151fbc0` | `ProcessEvent`: an event graph (flag 0x8000) has one set of variables for all of its calls, which its class returns (+0x338) | `Hands::present`, `Hands::ray` |
| `142a180e0` | `K2_IsTimerActiveHandle`: also yes for a timer that ends just now | `Hands::switch`, `Legs::end_time`, `Wings::end_time` |
| `1431ca050`, `142a17e40`, `1430715e0` | `K2_GetTimerRemainingTimeHandle`: the end minus the clock (+0x140), in 64 bits and then rounded to 32. It is 0 for a timer whose function runs (state 3), the whole time for one that only waits in the list (state 0), and -1 for none | `Memory::left`, `Clock::left` |
| `1430735f0`, `143073960`, `143073d30` | go through the set of all that runs, place by place, and put each of it behind what it waits for | the order in a frame |

### View and weapon of the player

| Address | What it does | Used for |
|---|---|---|
| `142f18700` | a frame of the controller: first what the keys and the mouse do (`142f20a50`), then the view turns (+0xae0) | `Hands::heed` |
| `142eff760`, `142f00760` | AddPitchInput and AddYawInput: add the input times the scale of the controller (+0x430) to what the view turns next | the strength of the recoil |
| `142f21840` | UpdateRotation: turns the view by that, lets the camera limit it (+0x770), keeps it (+0x688) and turns the body (+0x700) | `Hands::heed` |
| `142ee8ef0`, `142ee7260`, `141291f30` | the camera adds the turn to the view, up, to the side and to its right side, and holds the first and the last of these within the limits of `142ed1a7c` | `level` |
| `142a26320`, `142a1e340` | collects what the keys of a frame do, and sorts it by the number of the press or release | `Hands::hear` |
| `142a241af` | gives each press or release a number, one of several places | the order of the keys |
| `142b2c250`, `142e89480`, `142e935b0` | first values of a character: its body turns with the view to the side only, and does it | `Camera::tilt` |
| `142c887d0`, `142cb1930`, `142cb2840`, `142ca8f10` | the arm that holds the camera: it runs in the group 4 of a frame, takes the view then, and keeps that relative to the body | `Camera::tilt` |
| `14317c890`, `142d37ae0` | `Array_Get`: a place that a list does not have gives 0 | `Shake::leap` |
| `142f20220` | the frame around that: forgets the input after it (`142f202e7`), so recoil turns the view in the next frame | the order in a frame |
| `142ed1a7c` | first values of the camera: at most 89.9° up and down, and 89.9° to each side | `Hands::heed`, `Hands::follow` |
| `1431a9a60`, `1412a09c0` | `RandomUnitVectorInConeInDegrees` and the drawing itself | `cone` |
| `1431a8ee0` | `RandomFloatInRange`: one draw from the first number to the second one | the recoil and the time to reload |
| `142d40860` | `RandomBoolWithWeight`: never without a weight, and else if the draw is not above it | `Dice::chance` |
| `143199880` | `InRange_FloatFloat`: whether a number is between two others, with or without each end | `Dice::weigh` |
| `1431a92f0`, `1431a9490` | `RandomInteger`, `RandomIntegerInRange`: the random number times the count without its decimals, and the last one for a random number of 1 | `Dice::pick` |
| `1431a8bc0` | `RandomBool`: yes from the 16,384th of the 32,768 numbers on | turns, signs |
| `14129c3f0` | turns a direction around an axis | `cone` |
| `140a9c6e0`, `140a81540` | `MapRangeClamped`: a range without a length counts as passed if the number is not below its end | `Hands::spread` |
| `1431956c0`, `141294680` | `FInterpTo`: at once at the goal if the square of the way is below 1e-8 | `Shake::heed`, sizes, terminal velocity, jetpacks |
| `142c8b880` | `ApplyDamage`: nothing for a damage of 0 | `Ground::hit`, `Stage::graze` |
| `142b4f190`, `142b4e7f0` | a ball or a ray looks for all or for the first in its way, with the flags 0x607. A ball without a way looks along +X | `Blast::direction`, `faces` |
| `142b78780`, `142bad9b0`, `142b9fc20` | tells both sides about a touch, if both notice touches and both have their collision on. So a ball notices nothing more after its end, and a touch without a way knows no place | `Hands::throw`, `Hands::land` |
| `143193af0`, `142d32610`, `142d32660` | `Ease`: 13 curves, and an even one for all other numbers | the recoil, `Ease::part`, `Curve::part` |

### Movement of projectiles

The table of this component is at `144358c40`. These functions do the same as those of KovaaKs, with the same numbers. **Like** is explained below.

| Address | What it does | In KovaaKs | Like |
|---|---|---|---|
| `142bbd360` | its movement in a frame | `142b9cf00` | 0.97 |
| `142bbcad0` | whether its movement goes on | `142b9c5c0` | 1.00 |
| `142ba9610` | how far it goes in a time | `142b891f0` | 1.00 |
| `142ba9d00` | its speed after a time | `142b898e0` | 1.00 |
| `142bb33b0` | its highest speed, if it has one above 0 | - | read here: `Ball::pulled` |
| `142bb1510`, `142ba0a30` | its first speed: the direction of the actor times `InitialSpeed`, or 1 cm/s without one | - | read here: `Hands::throw` |
| `142badc30` | its gravity | `142b8dc30` | 1.00 |
| `142bb0170` | it bounces | `142b90160` | 0.99 |
| `142ba91f0` | speed after bouncing | `142b88dd0` | the same steps, some in another order |
| `142baf920` | a step of its movement hits something | `142b8f900` | 0.98 |
| `142bafa80` | goes on after a hit | `142b8fa60` | the same steps, some in another order |
| `142bb02f0` | slides along something | `142b902f0` | the same steps, some in another order |
| `142bbcfb0` | stops moving | `142b9cb40` | 0.98 |

### Movement component

These functions were compared with those of KovaaKs that the simulation follows: all calls, comparisons, additions, products and numbers, in
their order. **Like** says which part of them is the same, where 1.00 is all. What differs below 1.00 is how the compiler has ordered or read
something, unless the row says more. The simulation moves the bots and the player of Aimbeast with them (`core/simulation/src/zones/feet.rs`).

| Address | Movement table | What it does | In KovaaKs | Like |
|---|---|---|---|---|
| `142a0e180` | +0x640 | StartNewPhysics | `142b4b130` | 0.97 |
| `1429ff830` | +0x950 | PerformMovement | `142b3c470` | 0.96 |
| `142a02b90` | +0x858 | PhysWalking | `142b3f7f0` | 0.98 |
| `1429fdcb0` | +0x890 | MoveAlongFloor | `141043640` | the same steps in the same order. KovaaKs only adds that it notes the speed along the floor |
| `142a0e7e0` | +0x708 | StepUp | `142b4b790` | 0.93 |
| `1429f9ec0` | +0x8c8 | FindFloor | `142b36920` | 0.87 |
| `1429f72b0` | +0x8d8 | ComputeFloorDist | `142b33de0` | 0.87 |
| `1429fa870` | +0x8e8 | FloorSweepTest | `142b372b0` | 1.00 |
| `1429fd320` | +0x848 | IsWalkable | `142b39e20` | 0.85 |
| `142b5e400` | - | direction out of the triangle that a capsule or a ball meets (`Frame::rise` in `obstacles/pushes.rs`, C-083) | `142b1a870` | the same steps in the same order, run with 60,000 triangles |
| `142b6cbc0` | - | such a direction after a scale | `142b291e0` | the same steps |
| `1429fd3e0` | +0x8c0 | IsWithinEdgeTolerance | `142b39ee0` | 1.00 |
| `1429f08b0` | +0x610 | AdjustFloorHeight | `142b2d710` | 0.86 |
| `1429f7b10` | +0x888 | way along a slope | `142b34580` | 0.93 |
| `1429fda40` | +0x8a0 | level speed on the ground | `142b3a580` | 0.91 |
| `142a0bbc0` | +0x4b8 | slides along a wall | `142b48b70` | 1.00 |
| `142a0f7f0` | +0x4c0 | slides between two walls | `142b4c7e0` | 0.94 |
| `142b99680` | - | the same of the class below it | `142b79190` | 0.94 |
| `142b9acf0` | - | the same of the class below it | `142b7a850` | 0.96 |
| `142a0e080` | +0x5f8 | begins to fall at an edge | `142b4b030` | 0.91 |
| `142b8f150` | - | moves a body until it meets something | `142b6e5d0` | 0.90 |
| `142b949a0` | - | moves it, and first out of what it is in | `142b742c0` | 0.80 |
| `142a05dd0` | +0x4a8 | gets out of something, by `142b944e0` | `142b42c60`, `142b73e10` | 1.00 and 0.94. The function `141043190` of KovaaKs, by which its bots go through walls, has no like |
| `1429fbf50` | +0x4a0 | way out of something | `142b38a30` | 0.88 |
| `142a01850` | +0x868 | PhysFlying | `142b3e4b0` | 0.96 |
| `142a003c0` | +0x748 | PhysFalling | `141044200` | 0.81, because KovaaKs has its own one. See below |
| `1429fea80` | +0x6b0 | NewFallVelocity | `142b3b650` | 0.89 |
| `1429fd1b0` | +0x8f0 | IsValidLandingSpot | `142b39cd0` | 1.00 |
| `142a0a680` | +0x8f8 | whether it looks for a floor at an edge | `142b475f0` | 0.91 |
| `1429fc8a0` | +0x8b0 | a slide does not lead farther up | `142b393c0` | 0.97 |
| `142b6a0e0` | - | SetCapsuleSize: neither size is below 0, the half height is at least the radius, and only what notices the body hears about it | - | - |
| `142ea4c10`, `142e8d6d0` | - | gives the shape of a body its size: the radius of a capsule is at least 0.1 cm but at most half of its height, and nothing is below 0.0001 cm | - | - |
| `1429ef140` | - | first values | `142b2c560` | 0.86 |

- **CalcVelocity** (`1429f2d90`, +0x6c0) and **ApplyVelocityBraking** (`1429f2210`, +0x8b8) are read as a whole. They are `Grip::change`.
- **PhysFalling** is read as a whole. It is that of KovaaKs without the changes of that game: it moves by the mean of its speeds before and after a part of its fall, loses its speed up or
  down when it lands, and goes on in the same frame. Its random push out of a ditch needs a perch radius (+0x1dc), which is 0.
- **First values** that no Blueprint of a bot changes: it walks 0.05 s at once at most (+0x29c), 8 times in a frame (+0x2a0), stops at the
  highest point of a jump up to 2 times (+0x2a4, 1 for the player), brakes in steps of 1/33 s (+0x1b0), and keeps its level speed on slopes
  (+0x387, first bit).

### Time lines

| Address | What it does |
|---|---|
| `143073010`, `143072fe0` | PlayFromStart, Play |
| `143075c90`, `143075cc0` | Reverse, ReverseFromEnd |
| `1430772c0`, `1430772f0` | SetNewTime, SetPlayRate |
| `143078eb0` | Stop |
| `143079cb0`, `143079760` | a step of a time line, and of its component |

### On somebody else

| Address | What it does | In the simulation |
|---|---|---|
| `142a09210`, `142b47870`, `142b31c80` | takes something new to stand on, and asks whether it carries characters | `Walker::jump_off` |
| `142e90c30` | the capsule of a character says no (+0x21a) | `Hit::other` |
| `1429fd420`, `1429faff0`, `1429fbd20` | jumps off, and draws the direction for it | `Loner::leave` |
| `1429fede0`, `1429fb4f0`, `142b3dfe0` | begins to walk or to fall, and takes the speed of what it stood on with it | `crowd::carry`, `rides::pull`, `Run::take_off`, `Walker::lose_floor` |
| `142e97570`, `142ee3070` | the speed that the physics has found for a body | `Obstacles::pace`, `Feet::drift` |
| `1429fc800` | begins a movement with the last launch, unless that is 0 | `Run::leave` |
| `142a10260`, `142a110f8` | goes along with what carries it | `Run::ride`, `Walker::ride` |
| `142a04a00`, `142a09e70` | tells about a landing, begins to walk after that, and goes on with the rest of the frame | `Run::tread`, `Run::go_on` |
| `142b46040`, `142b42620` | sets the count of jumps to 0, once it walks | `Spring::land` |
| `142bac380` | the end of a movement: first what the body came to and left, then what it hit | `Stage::live` |
| `142b3dd50` | adds how fast the side of that turns | `Blocker::speed_at` |
| `142e935b0` | turns a character with the view of its controller | `Feet::look` |
| `142e8c9d0`, `142eead50` | tells the physics where a body goes in a frame | `Feet::look` |
| `18011a880` in `PhysX3_x64` | finds out how fast a body moved and turned in the last frame that the physics did not move itself | `Feet::look` |
| `1429f4bc0` | ends the walk of a frame when there is no floor any more | `Walker::walk` |
| `1429ff230` | a teleport is over: falls unless it has something to stand on, a floor at most 2.4 cm below and no speed up. The way out throws everybody all the same | `Run::pass_through` |
| `142a4cd20`, `142d53320` | puts an actor to a place, first where it has room, and tells it only then | `Run::pass_through` |
| `142a497a0`, `142bb3630` | puts an actor to a place without looking for room and without telling it | `Run::look_around` |
| `142bc3550` | first values of the mesh of a block: it has the collision profile `BlockAllDynamic` | `Run::thaw` |
| `142b3dec0` | where the thing is that carries somebody: its place and turn, as no mesh of a block has bones | `rides::carried` |
| `14152dac0`, `14151f080` | calls something of an object. Nothing happens if that is missing or destroyed (`14151f13d`), and then a result is 0 | `Hands::is_gone`, `Stage::answer` |
| `142d509f0`, `142a32e60`, `142b8140f` | destroys an actor, which leaves all that it touches (`142d50ceb`) and tells the others | `Stage::destroy_one`, `Stage::lose` |
| `1431ada90`, `1412c78e0`, `1413327b0` | `UtcNow`, in whole milliseconds | `Clock::shorten` |
| `143196b50`, `142d36fc0`, `143198700` | `FromSeconds`, which rounds to whole ticks of 0.1 µs, and `GetTotalSeconds` in 32 bits | `Clock::shorten` |
| `142c02690`, `143373b20`, `142b46490` | `Possess`: ends the presses and the count of jumps, and begins to walk or to fall | the begin of a life |
| `1429f5960` | forgets the launch that waits for the next movement (+0x3c0), and all forces (`ClearAccumulatedForces`) | `Actor::depart`, `Carried::settle` |
| `142c023d0`, `142b46490`, `142a09240` | a controller takes a body, which starts again and begins to walk, or to fall if nothing carries it | `Walker::wake` |
| `140b719c0` | begins once more to move as it does already (`RefreshCharacterMovementComponent`) | `Walker::wake` |
| `142b7f570`, `142a349b0` | tells both bodies of a touch, and turns the side round for the one that did not move | `Stage::nudge`, `Stage::push` |
| `1408787c0`, `1408756d0` | makes an object from a file (`RamaSave_LoadStaticDataFromFile`): none without a file, with a format below 6, without an object or with an unknown class. No damage after that matters | `opens` in `file/format.rs` |

### Order of a frame

| Address | What it does |
|---|---|
| `1430789c0`, `1430736c0`, `143073d30` | begins the groups of a frame, and queues what runs in them, first what others wait for |
| `14306bca0`, `1411e1ac0`, `1411e0a30` | lets go what has waited, adds it at the end of the queue, and takes the first one from it |
| `142bf2720`, `142b93610` | the movement waits for the controller, and the actor waits for the movement |
| `1429f8170`, `142b33b90`, `1429f9990` | the movement asks for the jump key first, which uses the jump up, and then moves with the last push (`1429ff830` at `1429ffac8`) |
| `142d4dac0` | takes the marks away with which `142d572c0` counts the delays of each object only once, at the begin of a frame (called at `142d5fff0`) |
| `140b710a0`, `142d5a7e0`, `143071250`, `143071500` | `ClearLatentActions`, a function of the game: notes all delays of an object, which the next call of `142d572c0` takes out of their list, and clears all timers whose functions belong to that object |
| `142d572c0`, `142d60a50` | ends the delays of one actor, or of all that had no frame of their own, whether they are hidden or not. All delays first take the frame, in the order of their places, those that are over leave the list, and then each of them does what it has waited for (`Queue` in `zones/agenda.rs`) |
| `142b33530`, `142b33b90`, `142b33da0`, `142b46040` | whether a character can jump, the jump key at the begin of a movement, how it is let go, and that the count of the jumps begins anew once the character walks (`Spring` in `zones/hops.rs`) |
| `14337df40` | a controller turns its character at once along the line from the eyes to its goal, or leaves it as it is without one. It keeps the part up only if the goal is a character, and does nothing if no angle differs by more than 0.001 degrees |
| `18002e980`, `1800c2e30`, `18002f7d0` in `PhysX3Common_x64.dll` | a trace against a box and against a convex body: one that begins in it, or on its side, meets it at once. One that begins inside of triangles does not (`Obstacles::contains`) |
| `142e935b0`, `142b2c250` | a character takes only those angles from its controller that it says itself, which is at first the one to the sides |
| `142b75360`, `142ba0a30` | all that moves something is in the first group of a frame, and a ball waits for nothing in it |
| `142a03820` | turns a character to where it moves, and stands it upright then. It does nothing for those of the game, which have neither of the two settings for that (+0x1f0) |
| `142a05b90` | a way to walk from a path: takes its height out on the ground and in a fall, and keeps its length |
| `1429fb330`, `1429faf70` | the share of the acceleration in the air: any but 0 counts, also one below it. The twin of KovaaKs is `142b379f0` | `Legs::begin_fall`, `Body::blow` |
| `142a0a530` | the steepest floor to walk on: cuts the angle to 0 to 90 degrees | `common_bodies.steepest` |
| `142a13ca0`, `142b6c390`, `142b4fa30`, `142b350a0`, `142b34cd0` | the look of a blink with an upright capsule: one that begins in something has met it at once, at its own place | `Obstacles::free_part` |
| `1429f80e0`, `142a065a0`, `1429f7220` | keys to acceleration: takes their height out, cuts them to a length of 1, and tells which share of the highest speed they have |
| `142a4d170` | a frame of an actor: `ReceiveTick` in its own time, then its delays and `MoveComponentTo` in the time of the world |
| `142a1cbc0` | a step of `MoveComponentTo`: which part of the way is behind it, with its slow begin, end or both, and that it ends once its time is there, a sum in 32 bits. One that has been stopped moves nothing, but this step still ends it, and what waits for its end comes. It turns the body on the same way | `blink_moves` and `blink_ends` in `constants/aimbeast/bursts.json`, `Actor::travel`, `Leaps::travel` |
| `142a19e50` | `MoveComponentTo`: always moves and turns (+0x4c and +0x30). One that runs already begins anew from where it is, and keeps its place in the list of the delays. Stop only marks it (+0x10) | `Leaps::begin`, `Bursts::blink` |
| `143372750`, `143371fc0`, `1433c0cf0`, `1433c0d80`, `1433c1a00` | `MoveToLocation`: a bot is at its goal, and gets no input, if that is no further away on the level than the radius of the path follower (+0x110) and no more than 1.05 of half its height above or below its feet. It gives no input itself | `Place::is_reached` |
| `1433d1d60`, `1433d3cb0`, `1433b4120`, `142a05b90` | a frame of the path follower: whether the bot is there, unless it falls, and else the input to the end of its way, without the part up | `Goal::follow`, `Place::direction` |
| `143379c00`, `14337c1e0`, `143375790`, `143376050`, `143379eb0`, `143393bb0` | the behavior tree: `RunBehaviorTree` makes and starts it, and each of its frames does one step, the task or the end after it | `Follower::asks` |
| `143077c80`, `14306a100`, `142a4a280`, `142b6a220`, `14337a7a0`, `143076260` | switches a step on or off, and runs a group of steps with what has been switched on since the last one | `Stage::arise`, `Carried::steps` |
| `142e9f020`, `1411494c0` | a controller gets a character: that loses its speed, but not a launch that waits | the begin of `Actor::inside`, `Carried::shoved` |
| `1430789c0`, `1430736c0`, `143073960`, `143073d30`, `14307c2f0` | the order of the steps of a frame: first those without an interval by their places, then those with one | the order in `Goal::follow` |
| `1433bfa70`, `1433d3030` | where a bot looks that walks and has no player to look at: beyond the end of its way. An idle path follower forgets that | `Goal::beyond` |
| `142e96710`, `142e89480` | the eyes of a character: 64 cm above its middle (+0x22c), from the first values of the class. `AB_M_BOT` names no others | `Markers::eyes` |
| `143371610`, `14337aab0`, `14337ab20`, `143366ad0`, `143374160` | what a controller looks at: a point or somebody for each number, of which each new one replaces the old one. `UnPossess` leaves them | `Gaze` |
| `1433d0620`, `142b75400`, `142b9bae0`, `142e9c820`, `142e9cc80` | that radius: a tenth of the radius that the movement component has for paths when the controller takes the bot over (`Possess`, 1067 and 1659 in `Respawn Bot At Location & Initiate`). It is -1 at first and then that of the capsule in the template, 40 cm, because only the begin of the actor sets it, and not a new size | `play_gaits.near` |
| `142f20220`, `142f18700`, `142f20a50` | a frame of the controller of the player: it handles the keys (0x142f1873f), and then turns the view and the body (0x142f18874) | `Hero::step`: `last` and `front` |
| `142a26320` | gives the keys to those who listen: first what a press or a release does (`142a27dc0`), then the axes (`142a28200`) |

### Traces

| Address in `PhysX3Common_x64.dll` | What it does | In the simulation |
|---|---|---|
| `1800157c0`, `18017e338` | a trace against a shape, and the table with a function for each kind of shape | - |
| `18002f150` | a trace against a capsule. One that begins in it, or on its edge, meets it at once (`18002f353` to `18002f362`) | `Capsule::way` |

### Functions of the Blueprints that the names in the code do not show

| Function | What it does | In the simulation |
|---|---|---|
| `AB_M_BOT` `Update Current Fly Up / Down Speed` 7676 | draws the speed of a flight of `V2` anew, always, only at a new direction or only by the timer | `renew_speed`, `renew_speed_by_turn` and `renew_speed_by_timer` in `constants/aimbeast/flight.json` |
| `AB_M_BOT` `Get Bot Center World Location` 7791 | the middle of the target, around which a bot that goes away closes spawn points | `Actor::middle` in `Stage::shut` |
| `AB_M_BOT` `Get Wall Detection Vectors New` 8487, `Check Ceiling Clearance` 7866 | from where on its body a bot looks, and how far for old files | `Actor::marks`, `Marks` |
| `AB_M_BOT` `Check & Limit Terminal Velocity` 8026 | brakes what falls too fast | `Actor::brake_fall` |
| `AB_M_BOT` `Jump In Air` 7856, `MultiJump` 86453, `TryStopJetpack` 105512 | jumps in the air, also of a dead bot | `Actor::answer_try`, `Carried::leap` |
| `AB_M_BOT` `Switch Mov Direction (L / R)` 99895, `(F / B)` 100345, 47087 to 47547 and 48149 to 48289 | takes the opposite direction of a recording, or chooses a new one, and does that only once in 0.05 s for each direction | `switch_sides` and `switch_ends` in `constants/aimbeast/walk.json` |
| `AB_M_BOT` `Reset Switch Directions` 103936, `ResetEnvironmentCheck` 103830 | opens at a new life what the turns away from walls and by events have locked, but leaves their delays | `Legs::keep` |
| `AB_M_BOT` `Disable Bot` 0 to 1605 | a death: first ends all delays, time lines and timers, and then calls the events for it | `Actor::depart`, `Actor::end_all` |
| `AB_M_BOT` `Reset Bot Variables` 0 to 1314 | what a new life forgets | `Legs::keep`, `Legs::revived`, `Wings::keep`, `Tries::appear`, `Carried` |
| `AB_M_BOT` `Add Movement Dodge Cooldowns` 7959 | delays the next direction of the other axes, or takes it at once | `Legs::cool`, `Wings::cool` |
| `AB_M_BOT` `Update Movement Speed` 8256 | the speed on the level, of which a flight by `V2 (LMP)` can take a part | `Wings::level` |
| `AB_M_BOT` `FlyUp/Down` 73905, `Force Fly Up/Down V2` 102834, `Force Next Fly Movement V2` 102038, `UpdateNextMovementUD` 101098 | an event sends a target up or down, a surface ends that, and the bot chooses its next direction | `Glide::begin`, `Wings::send`, and `send`, `surface_is_close` and `choose` in `constants/aimbeast/flight.json` |
| `AB_M_BOT` `ForceNextFlyMovement` 74334, `Fly_TL_Linear__UpdateFunc` 105766 | the ways of a target with `V1` over its lives | `Glide::look`, `Glide::after` |
| `AB_M_BOT` `UpdateNextMovementLR` 62758, `UpdateNextMovementTimeLR` 2655, `InitLMP` 73548 | what is left of a walk for a bot without a movement of its own | `Legs::left`, `Actor::go_on_still` |
| `141294620`, `141294680` | `FInterpTo_Constant` and `FInterpTo`: the first one goes away from its goal with a step below 0, and the second one is at its goal at once if its speed is not above 0 | `toward` of the rules (docs/logic.md), `FallBrake::slow` |
| `142eb4d50` | makes the shape of a body for the engine: a size below 0 mirrors it. Read up to `142eb4de4` | `Actor::put_on` |
| `142a180e0`, `14306d5e0` | whether a timer counts as active: also while its function runs | `Legs::end_time`, `Wings::end_time` |
| `AB_M_BOT` `Jetpack Braking` 8043 | slows down a fall | `Burner::push` |
| `AB_M_BOT` `GetDirectionFromMap` 6880, `CheckIfOnlyOneDirectionIs >0` 7169 | draws the direction of a leap or a blink by its weights | `draw_way` and `find_way` in `constants/aimbeast/bursts.json`, but only for weights from 0 up |
| `AB_M_BOT` `Load Bot Config` 0 to 191 and 16799 to 18334 | takes nothing from a file whose kind of movement profiles it does not know, and draws the first profile by the weights | `is_unread` in `file/files.rs`, `Profiles::drawn` |
| `AI_Spawner_Manager` `Update Bots Number` 0 to 1913 | another number of bots by an event: a larger one brings as many new bots into the pool as the difference, also from a number below 0 | `stage/events.rs`, `Stage::asked` |
| `AI_Spawn` `Get Spawns In Disable Range` 0 to 82 | knows two shapes around a bot, and closes nothing for any other | `reach` in `play/gates.rs` |
| `AB_M_BOT` `Unbind All Events Bindings` 7827 | a bot that goes away stops hearing most of its events | `Heard` in `zones/carried.rs` |
| `AB_M_BOT` `Get Bot Horizontal & Vertical Velocity` 8056 | numbers for `DebugBot` | only shown |
| `AB_M_BOT` `Update Debug` 8104 | shows or hides the help for `DebugBot` at the bot, at each spawn and when the player switches it | only shown |
| `AB_M_BOT` `Update Healthbar Position` 7467 | hangs the health bar on the part of the body that fits the type of the bot. Nothing in the decompiled files calls it | only shown |
| `AB_M_BOT` `Resolve Sound From Filename` 7839 | the sound of a shot and of a spawn, from the game or from a file of the player | only shown |
| `AB_M_BOT` `ReloadConfig` 60703 | health bars, outlines, skins and sounds | only shown |
| `AB_C_Trainer` `UpdateCharacterConfigOnly` 4235 | what the player has set for the camera, the sights, the sounds and the looks, after the menu. Nothing of the movement | a setting of the player |
| `AB_C_Trainer` `UpdateCharacter` 5232 to 10762 | the numbers of the player and of the weapon as the files have them, also below 0 | `core/trainers/aimbeast`: `read/player.rs`, `crouch/player.rs`, `play/firearms.rs`, `Profile::signed` |
| `AB_C_Trainer` keys 16262 to 27011 and 28882 | jump, crouch, leap, blink and the axes, along the turn of the body from the last frame | `zones/hero.rs` and `zones/hero/leaps.rs` |
| `AB_C_Trainer` `AbilityCooldown` 75085, 63801 | how long the player waits for the next leap or blink | `Leaps::cool` |
| `AB_C_Trainer` `StartPossession` 52355, `UpdateNextMovementPosition` 53067, `UpdateMovementTDS` 54903 and 0 to 21766, `AdjustMovementTDS` 59074, `CheckWallDistance` 59988, `EnvironmentCheck` 61992, `IdleATimer` 62859, `JumpATimer` 63160 | the recording that moves the player | `zones/reins.rs`, `zones/takes.rs` |
| `AB_C_Trainer` 39092 to 39921, `UpdateCurrentPlayerMovement` 42916, `StartMovementTimeCount` 43549, `T_HUD` 40457 to 44418 and 48556 to 50281 | how long the player moves where, and the points for that | `stage/strides.rs` |
| `T_HUD` `EndSession` 8777 to 9348, `StopScoringTimers` 42096, `ClearSpawning` 16302 | the end of a run: stops the timers, puts bots back into their pool, and reckons the score and stops the weapon of the player (`ForceStopFire`) after that, each time that something calls it | `Stage::end_session`, `Tally::reckon`, `Hands::switch` |
| `AI_Spawner_Manager` `Stop AI Spawner`, `Reset Bots Pool` 344 to 1026, `Unbind Scenario Events Dispatchers` 9797 | goes through a list by numbers that gets shorter meanwhile, so every other bot stays and is in the pool too, and an odd number leaves an empty place. The events only hear about the number of bots then | `Stage::reset_pool`, `Stage::keep`, `Stage::notice`, `Spawner::stop` |
| `T_HUD` `RestartSession` 7080 to 8482, `AI_Spawner_Manager` `Start Spawning AI` 5971 to 6663, `AI_Spawn` `Reset Spawn Protection` 942, `Container` `ResetContainer` 1845 to 2610 | begins a run again, with the bots and their pool as they are. Nothing stops a container on its way back (`142b53603` leaves out triangles) | `session/anew.rs`, `stage/anew.rs`, `Spawner::begin_anew`, `Containers::begin` |
| `AB_C_Trainer` `Crouch_TL` 62513, `Reset Crouched` 78843 | the camera goes from 75 cm down to 45 cm, and back at once | `Hero::nod` |
| `AB_C_Trainer` `Toggle Freeze Character` 4105 | holds the player still before and after a run | no run has such a time, and it begins as at the end of one (`Run::thaw`) |
| `AB_C_Trainer` `TPMainSpawn` 66803 to 67959 | the first life of a run that begins again: place, health, speed and recoil. Whether the view turns too is a setting of the player, and here it always does | `Hero::restart` |
| `AB_C_Trainer` `RespawnAtRandomSpawnPoint` 65734 to 66802 | a new life of the player: place, health, speed, view and recoil, but not the crouch | `zones/hero.rs`, `Shake::forget` |
| `AB_C_Trainer` `Fire`, `ForceFire`, `StopFiring` 32604 to 33554 and 37596 | a click, the timer and letting go | `Hands::handle`, `Hands::click`, `Hands::fire`, `Hands::let_go` |
| `AB_C_Trainer` `Override Weapon` 0 to 4343 | another weapon by an event, in the middle of a shot too | `Hands::switch` |
| `AB_C_Trainer` 9405 to 12614 | bullets of a burst, projectiles, rays and what they hit, and the last bullet | `Hands::go_on`, `Hands::shoot`, `Hands::meet` |
| `AB_C_Trainer` `GetShotLinetracePositions` 5126 | from where and where a bullet flies | `Hands::way`, `Hands::spread` |
| `AB_C_Trainer` `GetRecoilYawAndPitchStrenght` 4988 | how far a shot turns the view | `Shake::leap`, `Shake::kick` |
| `AB_C_Trainer` `Aimpunch_TL` 28690, 28769 and 28849 | a hit of a bot turns the view | `hands/flinch.rs` |
| `AB_C_Trainer` `ReceiveAnyDamage` 64427 | damage to the player, and the next life | `Hero::suffer` |
| `AB_C_Trainer` `Hit` 34222 to 36905 | damage, health, pushes, hits and kills, and what they bring back to the magazine | `Hands::strike`, `Hands::slay`, `Ground::hit` |
| `AB_Projectile` 603 to 772 and 2479 to 7258 | what a projectile of the player touches, its end and its explosion | `hands/balls.rs`, `session/blast.rs` |
| `AB_C_Trainer_Bot` `AdjustLeapAmount` 520 | the arms of the player after a leap | only shown |

### Functions of the Blueprints that play a scenario

Every function and event of the Blueprints that take part in a run. "only shown" changes nothing but looks and sounds, "in part" says what is missing.

| Function | What it does | In AimPort | Read |
|---|---|---|---|
| `AB_M_BOT` `InitializeBot` | begins all timers of a life | `Actor::inside`, `Vitals::new` | in part: a profile that changes without `EnableBotMovement?` does not choose the place anew |
| `AB_M_BOT` `Reset Initialize` | lets the next life begin them again | a new `Actor` | whole |
| `AB_M_BOT` `ReceiveBeginPlay` | finds its controller and reads the looks of the user | - | only shown |
| `AB_M_BOT` `ReloadConfig` | health bars, outlines, skins and sounds | - | only shown |
| `AB_M_BOT` `StartLifetime` | ends a bot after its time | `stage/vitals.rs` | whole |
| `AB_M_BOT` `Load Bot Config` | takes over the numbers of a bot file | `read/bots.rs`, `body/read.rs`, `play.rs`, `play/gaits.rs`, `play/legs.rs`, `play/customs.rs` | whole |
| `AB_M_BOT` `Load Data From Profile` | takes over its movement profiles and its weapon | `file/files.rs`, `read/movement.rs` | whole for a scenario that the game starts, which has all its files |
| `AB_M_BOT` `LoadMovementProfile` | takes over the numbers of a movement profile | `play/gaits.rs`, `play/legs.rs`, `jump/hops.rs`, `Actor::adapt` | whole |
| `AB_M_BOT` `GetNextMovementProfile` | the next profile in turn | `Profiles::next` | whole |
| `AB_M_BOT` `GetCurrentMovProfileName` | a name | - | only shown |
| `AB_M_BOT` `Get Movement Profile Override Swap Times` | own times of a profile | `own_time`, `play/gaits.rs` | whole |
| `AB_M_BOT` `SwapMovProfileATimer` | changes the profile after a time | `Actor::choose` | in part: a profile that changes without `EnableBotMovement?` does not choose the place anew |
| `AB_M_BOT` `StartSwapMovProfileATimer` | begins that | `pattern_end`, `swap_again` | whole |
| `AB_M_BOT` `Reset Bot Variables` | what a new life forgets | `Actor::inside`, `zones/carried.rs` | whole |
| `AB_M_BOT` `Respawn Bot At Location & Initiate` | puts a bot into a new life | `Spawner::place`, `Actor::inside`, `carry_on`, and `Stage::strand` for one that still lives and finds no room | whole, but the last one only gets the body of the new file |
| `AB_M_BOT` `Disable Bot` | ends a life | `stage/chain.rs`, `Actor::end_all`, `depart` | whole |
| `AB_M_BOT` `Disable Spawn` | closes spawn points near a dead bot | `stage/gates.rs` `shut`, `close`, `close_around` | in part: its branches are there, not compared step by step |
| `AB_M_BOT` `Unbind All Events Bindings` | which events a dead bot still hears | `Heard` | whole |
| `AB_M_BOT` `Reset Jump Timer` | begins the time to the next jump anew | `jump/hops.rs` `restarts` | whole |
| `AB_M_BOT` `Reset Multi Jump`, `Reset Crouch`, `Reset Shooting`, `Reset Fly Initiate`, `Reset Fly V2`, `Reset Collision Filters` | what a new life opens again | `tries.json`, `zones/reels.rs`, `Rifle::appear`, `Wings::keep` | whole |
| `AB_M_BOT` `ResetEnvironmentCheck`, `Reset Switch Directions` | opens the gates of turns | `reset` in `walk.json` | whole |
| `AB_M_BOT` `Reset Leap`, `Cancel Blink` | ends a leap and a blink with the life | `Bursts::go_on_from` | whole |
| `AB_M_BOT` `Clear Swap Pause Timers`, `Swap Pause LR Timer Finished`, `Swap Pause FB Timer Finished` | the pause between two directions | `steer_sides`, `*_pause_is_over` in `walk.json` | whole |
| `AB_M_BOT` `UpdateNextMovementLR`, `UpdateNextMovementTimeLR` | chooses the next direction to a side and its time | `choose_sides` to `take_any_side`, `wait_for_sides` in `walk.json` | whole |
| `AB_M_BOT` `UpdateNextMovementFB`, `UpdateNextMovementTimeFB` | the same ahead and back | `choose_ends` to `take_any_end` in `walk.json` | whole |
| `AB_M_BOT` `UpdateNextMovementPosition` | where the bot walks to | `Goal`, `Actor::choose_goal` | whole |
| `AB_M_BOT` `Check Next Movement Changed` | whether the direction is another one | `Goal::turned` | whole |
| `AB_M_BOT` `Add Movement Dodge Cooldowns` | how one axis delays the others | `cool_*`, `delay_*` in `walk.json`, `actor/links.rs` | whole |
| `AB_M_BOT` `Update Movement Speed` | the speed over the ground | `Actor::hurry`, `Run::limit`, `Wings::level` | whole |
| `AB_M_BOT` `OverrideNextMovementLR`, `OverrideNextMovementFB` | sets a direction from outside | `steer_sides`, `steer_ends`, `go_to_*` in `walk.json` | whole |
| `AB_M_BOT` `Switch Mov Direction (L / R)`, `Switch Mov Direction (F / B)` | turns around by an event | `switch_*` in `walk.json` | whole |
| `AB_M_BOT` `IdleATimer`, `IdleTimerEvent` | stops now and then | `try_to_stop`, `move_again` in `tries.json` | whole |
| `AB_M_BOT` `JumpATimer`, `JumpTimerEvent` | jumps now and then | `zones/hops.rs`, `Actor::hop` | in part: nothing ends a look after 100 m |
| `AB_M_BOT` `CrouchATimer`, `CrouchTimerEvent` | crouches now and then | `try_to_crouch`, `stand_up` in `tries.json` | whole |
| `AB_M_BOT` `CrouchTL` | how a crouch goes on over 0.05 s | `Actor::squat`, `zones/reels.rs` | whole |
| `AB_M_BOT` `MultiJumpATimer`, `MultiJump`, `MultiJumpTimerEvent`, `Jump In Air` | several jumps in the air | `try_to_jump`, `jump`, `jumped` in `tries.json`, `Actor::answer_try` | whole |
| `AB_M_BOT` `InitLMP` | begins to walk by a profile | `Actor::change_gait`, `change_legs`, `Legs::begin` | whole |
| `AB_M_BOT` `OnLanded` | a landing | `strides.rs`, `Hopper::land` | whole |
| `AB_M_BOT` `ReceiveTick` | the step of a bot in a frame | `Actor::act` | whole |
| `AB_M_BOT` `Check & Limit Terminal Velocity` | brakes what falls too fast | `FallBrake::slow` | whole |
| `AB_M_BOT` `Get Session Time Left Alpha` | which part of the time is left | `Clock::share`, `Actor::hurry_up` | whole for a run with a time limit |
| `AB_M_BOT` `EnvironmentCheck`, `CheckWallDistance` | looks for walls and for the player | `look_*` in `walk.json`, `zones/legs.rs`, `zones/wings.rs`, `zones/perch.rs` | whole |
| `AB_M_BOT` `Get Wall Detection Vectors New` | from where to where it looks | `Actor::marks`, `zones/marks.rs` | whole but for the type HUMAN |
| `AB_M_BOT` `Get Wall Detection Vectors` | an older way for that | - | nothing calls it |
| `AB_M_BOT` `Check Ceiling Clearance` | whether there is room above | `headroom`, `room_along` | in part: nothing ends a look after 100 m |
| `AB_M_BOT` `Check Floor Clearance` | whether there is room below | `legroom` | in part: nothing ends a look after 100 m |
| `AB_M_BOT` `Get Bot Center World Location` | the middle of the target | `Actor::middle` | whole but for the type HUMAN |
| `AB_M_BOT` `GetPlayerActor` | who the player is | `stage/play.rs`, `zones/hero.rs` | whole |
| `AB_M_BOT` `InitTDS`, `UpdateMovementTDS`, `AdjustMovementTDS` | a recording moves the bot | `zones/takes.rs`, `adjust` in `walk.json` | whole |
| `AB_M_BOT` `IsBotInCover?` | whether it sees the player | `fire/rifle.rs` | whole but for the type HUMAN |
| `AB_M_BOT` `FlyUp/Down`, `ForceNextFlyMovement`, `UnlockFlyChecking` | ways up and down by events (V1) | `zones/glide.rs`, `Wings::send` | whole |
| `AB_M_BOT` `FlyUp/Down_TL` | the frame of a flight by times, and its begin | `move`, `take_off`, `fly`, `find_drain` in `flight.json`, `Actor::fly_by` | whole |
| `AB_M_BOT` `UpdateNextMovementUD`, `UpdateNextMovementTimeUD`, `Update Next Fly Movement`, `Initiate Fly Up/Down`, `Force Next Fly Movement V2`, `InitFlySystem` | the next way up or down and its time (V2) | `choose` to `plan_up`, `take_next`, `begin` in `flight.json` | whole |
| `AB_M_BOT` `Force Fly Up/Down V2` | an event sends a bot up or down | `send` in `flight.json`, `Done::Glide` | whole |
| `AB_M_BOT` `Fly_TL_Linear`, `Fly_TL_Smooth_N` | how such a way goes on | `Glide::fly`, `Curve::part` | whole |
| `AB_M_BOT` `Resolve Next Fly Location` | the height of the next frame | `fly`, `ceiling.limit`, `floor.limit` in `flight.json` | whole |
| `AB_M_BOT` `Update Fly V2 Acceleration` | how a flight gets faster and slower | `change_speed`, `change_share` in `flight.json` | whole |
| `AB_M_BOT` `Jetpack_Acceleration_TL`, `JetpackATimer`, `TryActivateJetpack`, `Jetpack Apply Force`, `TryStopJetpack`, `Force Activate Jetpack`, `Update Jetpack Air Control`, `Jetpack Braking` | the jetpack | `core/physics/src/jet.rs`, `Actor::blaze` | whole |
| `AB_M_BOT` `InitEvents`, `Get Event Interval` | which events a bot hears, and after which time a timer comes | `common/events/read.rs`, `Due::new` | whole |
| `AB_M_BOT` `EventNOnHit`, `EventNOnDestroyed`, `EventNOnJump`, `EventNOnLanded`, `EventNOnBlink`, `EventNOnLeap`, `EventNOnSpawn`, `EventNOnDespawn`, `EventNOnDirectionChangedLR`, `EventNOnDirectionChangedFB`, `EventNOnDirectionChangedUD`, `EventNTimer`, `EventNComponentHit` | the five events of a bot (N is 1 to 5, all alike) with all that they do | `zones/acts.rs`, `Actor::perform` | whole |
| `AB_M_BOT` `Blink ATimer`, `Blink`, `Leap ATimer`, `Leap` | when it blinks and leaps | `bursts.json` | whole |
| `AB_M_BOT` `Get Blink End Location`, `Blink Direction To Vector` | where a blink ends | `aim_blink`, `turn` in `bursts.json`, `zones/bursts.rs` | whole |
| `AB_M_BOT` `LoadBotModel` | the body of a bot | `body/read.rs`, `Actor::dress`, `fit` | in part: an unknown `BotType` is a capsule. Else whole but for the model of the type HUMAN |
| `AB_M_BOT` `Update Bot Size By Multiplier` | another size | `Actor::wear`, `put_on` | whole |
| `AB_M_BOT` `InitSizeChange`, `Start_Size_TL`, `Mid_Size_TL`, `End_Size_TL` | sizes one after the other | `zones/growth.rs` | whole |
| `AB_M_BOT` `Health_Based_Size_Shifting_TL`, `Session_Time_Size_Shifting_TL` | sizes by the health or the time | `Shrinking` | whole |
| `AB_M_BOT` `Update Capsule Humanoid Skin Location`, `Update Capsule Humanoid Skin`, `Get Capsule Humanoid Skin Mesh Scale` | a model over a capsule, which nothing can hit | - | only shown |
| `AB_M_BOT` `ShootingTimer` | when it shoots | `fire/rifle.rs` `pull`, `go_on` | whole |
| `AB_M_BOT` `Accuracy Offset` | how far it misses | `Rifle::aside` | whole |
| `AB_M_BOT` `Get Shooting Start Point` | from where it shoots | `body/read.rs` `muzzle` | in part: a bot of the type HUMAN never shoots |
| `AB_M_BOT` `ApplyKnockback` | pushes the player | `Hero::shove` | whole |
| `AB_M_BOT` `Apply Slow`, `SlowEnemy` | makes slower for a time | `Actor::slow`, `Hero::slow` | whole |
| `AB_M_BOT` `ReceiveAnyDamage` | takes health away and ends a life | `Actor::hit`, `Stage::wound` | whole |
| `AB_M_BOT` `HealthRegen` | brings health back | `Stage::heal`, `mend` | whole |
| `AB_M_BOT` `Update Points` | points of an event | `Stage::asked` | whole |
| `AB_M_BOT` `OnBotKilledPlayer` | what a bot gets for a death of the player | `Rifle::refill` | whole |
| `AB_M_BOT` `BndEvt__CapsuleComponent_K2Node_ComponentBoundEvent_0_ComponentBeginOverlapSignature__DelegateSignature` | touches kill blocks, end blocks and containers | `stage/fields.rs`, `Stage::despawn` | whole but for containers |
| `AB_M_BOT` `SpawnShootingEffects`, `RandomRotatorWithRange`, `PlayShootSound`, `Update Hit Color Alpha`, `Hit Head Color Anim`, `Hit Body Color Anim`, `Play Hit Head Color Anim`, `Play Hit Body Color Anim`, `DebugBot`, `Update Debug`, `Update Healthbar Position`, `Resolve Sound From Filename`, `Get Bot Horizontal & Vertical Velocity` | flashes, casings, sounds, colours and help for the makers | - | only shown |
| `AB_C_Trainer` `InpActEvt_Jump`, `InpActEvt_Crouch`, `InpAxisEvt_MoveForward`, `InpAxisEvt_MoveRight`, `InpAxisEvt_MoveBackward`, `InpAxisEvt_MoveLeft` | the keys that move the player | `zones/hero.rs`, `zones/hops.rs` | whole for a crouch that is held. A crouch that switches is a setting of the player |
| `AB_C_Trainer` `InpActEvt_Leap`, `InpActEvt_Blink`, `StartAbilityCooldown`, `AbilityCooldown`, `Reset Leap/Blink` | leaps and blinks of the player | `zones/hero/leaps.rs` | whole |
| `AB_C_Trainer` `InpActEvt_MoveForward`, `InpActEvt_MoveBackward`, `InpActEvt_MoveRight`, `InpActEvt_MoveLeft`, `UpdateCurrentPlayerMovement`, `StartMovementTimeCount`, `ResetMovementTime`, `StopMovementTime`, `UpdateInfo`, `UpdatePlayerStats` | how long the player moves where, and what the score learns | `stage/strides.rs`, `Tally::tell` | in part: several keys of one frame lose their order; the bullets that are left are shown in another way |
| `AB_C_Trainer` `CheckIfIdle`, `SmartMovementControl` | whether the player holds a key | `zones/takes.rs`, `zones/reins.rs` | whole |
| `AB_C_Trainer` `InpAxisEvt_LookVertical`, `InpAxisEvt_LookHorizontal` | the sticks of a controller | - | not built, docs/app.md |
| `AB_C_Trainer` `Crouch_TL`, `Reset Crouched` | the height of the camera | `Hero::nod` | whole |
| `AB_C_Trainer` `ReceiveTick` | the step of the player in a frame | `zones/hero.rs`, `zones/reins.rs` | whole |
| `AB_C_Trainer` `OnLanded`, `TL_Walk`, `TL_Breathing`, `Play Footsteps`, `Play Land Sound`, `UpdateLastMovementInputTime`, `UpdateWeaponSway` | sounds, the sway of the weapon and a text | - | only shown |
| `AB_C_Trainer` `InitPossession`, `UpdateMovementTDS` | reads the recording that moves the player, and plays it | `read/player.rs`, `zones/takes.rs` | whole |
| `AB_C_Trainer` `StartPossession`, `UpdateNextMovementPosition`, `AdjustMovementTDS`, `CheckWallDistance`, `EnvironmentCheck`, `IdleATimer`, `JumpATimer` | the recording moves the player | `zones/reins.rs` | whole |
| `AB_C_Trainer` `StopPossession`, `ReceiveUnpossessed` | ends that | - | only between runs |
| `AB_C_Trainer` `ReceiveAnyDamage` | damage to the player, and the next life | `Hero::suffer` | whole |
| `AB_C_Trainer` `BndEvt__CapsuleComponent_K2Node_ComponentBoundEvent_0_ComponentBeginOverlapSignature__DelegateSignature` | touches kill blocks and end blocks | `stage/fields.rs`, `Hero` | whole but for containers |
| `AB_C_Trainer` `TPMainSpawn` | the place at the begin of a run | `zones/hero.rs` | in part: the first view is always that of the first spawn point |
| `AB_C_Trainer` `RespawnAtRandomSpawnPoint`, `LaunchpadFix` | a new life of the player | `zones/hero.rs`, `Step::Throw` | in part: a scene that is only watched keeps the first view |
| `AB_C_Trainer` `Toggle Freeze Character` | holds the player still before a run | `Run::thaw` | whole for the begin of a run. The time before it is not played |
| `AB_C_Trainer` `ResetStats` | what a new run forgets | a new state | whole |
| `AB_C_Trainer` `UpdateCharacter` | the numbers of the player and the weapon | `body/read.rs`, `crouch/player.rs`, `read/player.rs`, `play/firearms.rs`, `play/customs.rs` | whole |
| `AB_C_Trainer` `UpdateCharacterConfigOnly` | what the player has set | - | a setting of the player |
| `AB_C_Trainer` `Fire`, `ForceFire`, `ForceStopFire`, `StopFiring`, `InpActEvt_Fire` | a click, the timer and letting go | `Hands::click`, `fire`, `let_go` | whole. Auto fire is a setting of the player |
| `AB_C_Trainer` `AddRecoil`, `AddRecoil_TL`, `ResetRecoil`, `ResetRecoil_TL`, `ResetRecoilState`, `On Pitch Added`, `On Yaw Added` | the recoil | `hands/shake.rs` | whole |
| `AB_C_Trainer` `GetRecoilYawAndPitchStrenght`, `UpdateMultishotRecoilOffset`, `GetShotLinetracePositions` | how far a shot turns the view, and where bullets fly | `Shake::leap`, `Hands::way`, `play/firearms.rs` | whole |
| `AB_C_Trainer` `AddAimpunch`, `Aimpunch_TL` | a hit of a bot turns the view | `hands/flinch.rs` | whole |
| `AB_C_Trainer` `Miss`, `Hit`, `CalculateHit`, `CalculateKill` | what a shot does | `Hands::miss`, `strike`, `slay`, `Ground::hit` | in part: once a shot brings the change of the weapon again that it comes from, no event waits for it any more |
| `AB_C_Trainer` `ReloadWeapon`, `Reload_TL`, `ReloadOnHit`, `ReloadOnKill`, `ReloadAmmoAmount`, `ForceReloadWeapon`, `CancelReload`, `ApplyWeaponReloadPenalty` | the magazine | `session/hands.rs` | whole |
| `AB_C_Trainer` `Override Weapon`, `Reset Weapon If Overwritten` | another weapon by an event | `Hands::switch` | in part: another weapon by an event comes after the whole event if that comes from the movement of a bot, from its size, from the death of the player or from the begin of a run. The first weapon of the next run is `Hands::begin_anew` |
| `AB_C_Trainer` `ADSin`, `InpActEvt_ADS`, `ForceStopADS`, `Force ADS`, `RefreshADS`, `RefreshWeaponADSCrosshair` | the sights | `Hands::hold` | whole for sights that are held. Their other settings are those of the player |
| `AB_C_Trainer` `ApplyKnockback` | pushes a bot | `Stage::shove` | whole |
| `AB_C_Trainer` `Update Auto Firing`, `UpdateAutoFireEnabledInConfig`, `ToggleAutoFire` | shooting without a click | `firesAlone` in `core/run.ts` of the page | a setting of the player, which is a switch under "Playing" |
| `AB_C_Trainer` `CalculateConsecutiveHits`, `CalculateTBK`, `CalculateKillTTK`, `SetKillTime` | numbers for the screen | - | only shown |
| `AB_C_Trainer` `Fire_Anim`, `Play Fire Anim`, `PlayLocalShootingEffects`, `SpawnShootingEffects`, `SpawnImpactEffects`, `RandomRotatorWithRange`, `LoadWeapon`, `GetCurrentWeaponDefaults`, `Hitmarker`, `Resolve Sound From Filename`, `Get Bodyshot & Headshot Pitch Decreased Values`, `Change Bot Color On Hit`, `ShowHealthbarOnHover`, `DebugRecoilOrigin`, `SwitchCamera`, `UpdateTPCamera`, `Mentronome_TL`, `StartMetronome`, `StopMetronome`, `MetronomeSwitch`, `Load Config Presets With Hotkey`, `HideHUD`, `InspectWeapon`, `PlaySound` | looks, sounds, the metronome, menus | - | only shown |
| `AI_Spawner_Manager` `Spawn AI`, `Start Spawning AI`, `Spawn Delay Ended`, `Close Cycle Bots Gate` | when the next bot comes, and which one | `stage/spawner.rs` | whole for the first run after a scenario was loaded |
| `AI_Spawner_Manager` `GetNextSpawnPoint` | where it comes | `Stage::next_gate`, `Search` | whole |
| `AI_Spawner_Manager` `Spawn Bot From Pool`, `Add Bots To Pool`, `OnBotDisabled`, `Reset Bots Pool`, `Update Bots Number` | the bots that wait and those that live | `stage/spawner.rs`, `stage/chain.rs` | whole for the first run after a scenario was loaded |
| `AI_Spawner_Manager` `Initiate Spawner Manager`, `LoadScenarioVariables`, `Populate Spawners Arrays` | takes over the numbers of a scenario | `play/customs.rs`, `play/gates.rs`, `play/events.rs` | whole |
| `AI_Spawner_Manager` `Init Events`, `Bind Scenario Events Dispatchers`, `Unbind Scenario Events Dispatchers`, `Event_Timer_N`, `Get Event Timer Duration`, `Clear Event Timers`, `Stop Events` | which events of a scenario wait for what (N is 1 to 10) | `Stage::begin`, `Stage::tick`, `Stage::pause` | whole |
| `AI_Spawner_Manager` `On Kills Amount Changed_Event`, `On Miss Amount Changed_Event`, `On Scenarios Seconds Changed_Event`, `On Bots Count Changed_Event`, `Check Events Kills Changed`, `Check Events Miss Amount Changed`, `Check Events Session Time Changed`, `Check Events Bots Amount Changed` | when these events come | `Stage::notice`, `Cue::hears` | whole |
| `AI_Spawner_Manager` `Execute Event` | what an event of a scenario does | `Stage::happen`, `act`, `destroy` | in part: another weapon by an event comes after the whole event if that comes from the movement of a bot, from its size, from the death of the player or from the begin of a run |
| `AI_Spawner_Manager` `Stop AI Spawner` | ends it with the run | `Spawner::stop` | whole |
| `AI_Spawner_Manager` `Get Random Weight` | draws one by its weight | `core/physics/src/heights/lots.rs` | whole |
| `AI_Spawner_Manager` `SortDisabledSpawnPoints`, `Disable Spawns Around Bots` | - | - | nothing calls them |
| `AI_Spawner_Manager` `ReceiveBeginPlay`, `Check Game Focus`, `Get Config`, `Update Bot Scale Multiplier 1` | the pause menu, the settings of the player and routines | - | settings of the player, or only shown |
| `AI_Spawn` `ReceiveBeginPlay`, `UpdateGroundPoint`, `Reset Spawn Protection`, `Enable AI Spawn`, `Init Spawn Protection Cooldown`, `DisableSpawn(Bot)`, `DisableSpawn`, `InitDisableSpawnBotLifetime`, `Get Spawns In Disable Range`, `IsAnyBotInRange?`, `Set Is Disabled`, `LoadSettings` | a spawn point: its ground, and how it closes and opens | `stage/gates.rs`, `play/gates.rs` | in part: sizes below 0 lose their sign |
| `AI_Spawn` `UserConstructionScript`, `OnRep_isDebug?` | its ball in the editor | - | only shown |
| `Container` `LoadContainerSettings`, `RefreshContainer`, `UpdateBlockCollisions` | the block of a container and what it stops | `play/containers.rs`, `map/read/containers.rs` | whole |
| `Container` `InitiateContainer`, `PlayEvent`, `PlaySessionTimeEventIfAvailable`, `PlayKillCountEventIfAvailable`, `GetRandomWeight`, `ResetContainer`, `ResetDoOnes` | when it moves, hides or goes, and where to | `stage/containers.rs` | in part: the first and last 0.001 % of a way are not left out |
| `Container` `CheckEndGame`, `CheckKill` | ends a run or takes a bot away | `stage/fields.rs` | whole |
| `Container` `HideBlockIfInvisible`, `UserConstructionScript`, `ClearTransformsArrays`, `UpdateTransformsArrays` | its material, and lists for the editor | - | only shown |
| `P_Spawn` `UserConstructionScript`, `UpdateArrowColor`, `UpdateArrowVisibility`, `RemoveSpawn`, `ReceiveBeginPlay` | a spawn point of the player in the editor | `AimPort` takes its place from the map | only shown |
| `Main_GI` `LoadScenario` | builds the map of a scenario and hands its files on | `map/read.rs`, `spawn/read.rs`, `zone/read.rs`, `play/containers.rs`, `play.rs` | whole |
| `Main_GI` `LoadRoutine`, `LoadRoutineScenario`, `Get Next Routine Scenario Index`, `Get Previous Routine Scenario Index`, `Filter Unavailable Scenario In Routine`, `UpdateRoutineWithProgress`, `ForceUpdateRoutineProgress` | routines: several scenarios with other limits, speeds and sizes | - | not built: routines are not played here |
| `Main_GI` `LoadWorkshopScenario`, `OnItemInstalled`, `LoadCustomScenario`, `SwitchToPlayMode`, `SwitchChallenge`, `ChangeGM`, `UpdateGamestates` | which files and which mode | - | hands files on. A run here is always that of a challenge |
| `Main_GI` `LoadMapEditor`, `ToggleDebugBots`, `Update Aiming Time`, `Start Scenario Time Tracking`, `UpdateGlobalMaterial`, `Update Bots Shading`, `Update Bots Shading Rotation`, `UpdateSkybox`, `UpdateTheme &Sky PreviewCapture`, `CreateGlobalDynM`, `Sync Player Auto Fire With Config`, `Resolve Play Launch Argument`, `ClearScenInfo` | the editor, looks, times for the statistics and settings of the player | - | does not affect play |
| `AB_C_Trainer` `UpdateAccuracy`, `UpdatePlayerYawAndPitch`, `UpdateHUDStats` | the share of hits, a turn of the view, and what the score learns | `Tally::score`, `Hands::heed`, `Tally::tell` | whole |
| `AB_C_Trainer` `InpAxisEvt_MouseHorizontal`, `InpAxisEvt_MouseVertical` | the mouse turns the view | `Hands::heed` | whole for a view of the strength 1 |
| `AB_C_Trainer` `OffsetShotCSGO`, `RefreshHPBarHealth`, `Load Config Preset`, `InpActEvt_Alt_Eight`, `InpActEvt_AnyKey`, `InpActEvt_FastRestart`, `InpActEvt_HideHUD`, `InpActEvt_InspectWeapon`, `InpActEvt_MetronomeSwitch`, `InpActEvt_PauseBack`, `InpActEvt_StartGame`, `InpActEvt_SwitchFPSTPS`, `InpActEvt_ToggleAutoFire` | an empty function, the health bar, presets and the keys for menus and looks | - | does not affect play |
| `AB_C_Trainer` `BndEvt` | touches of the capsule | `stage/fields.rs` | whole |
| `AB_M_BOT` `BndEvt` | touches of the capsule | `stage/fields.rs` | whole |
| `AB_M_BOT` `OnRep_ForcingFlying?`, `BotHitDN` | opens the gate of the walls after a flight, and a number that is shown | `is_locked` in `flight.json` | whole |
| `AB_Projectile` `BndEvt`, `DestroyProjectile`, `UserConstructionScript`, `ReceiveBeginPlay`, `ApplyKnockback`, `Accuracy Offset`, `SpawnImpactEffects` | a ball of the player or of a bot | `hands/balls.rs`, `session/blast.rs`, `fire/balls.rs` | whole |
| `Container` `StartTransformTransition`, `StopTransformTransition`, `TimerEvent`, `TransformTranslation_TL`, `ReceiveBeginPlay` | how a container moves | `stage/containers.rs` | in part: the first and last 0.001 % of a way are not left out |
| `LaunchPad` `BndEvt`, `Force Check Overlap`, `LoadLaunchPadSettings`, `UpdateLaunchpad`, `UserConstructionScript` | who touches a launch pad, and its numbers | `zone/read.rs`, `zones/doors.rs` | whole |
| `LaunchPad` `Blink_TL` | its colour | - | only shown |
| `Teleporter` `BndEvt`, `BreakLoop`, `ClosePortal`, `OpenPortal`, `LoadTeleporterSettings`, `UpdateArrowVisibility`, `ReceiveBeginPlay` | who touches a teleporter, and its numbers | `zone/read.rs`, `zones/doors.rs` | whole |
| `AB_Bot_Controller` `ReceivePossess`, `ReceiveTick` | remembers the bot, runs a tree without tasks and copies where it goes | - | nothing to follow |
| `Aimbeast_Functions_Lib` `Load Scenario Data From Folder`, `Load Scenario Data From Custom` | reads all files of a scenario, and refuses it if one is missing | `file/files.rs`, `play/needs.rs`, `play/events.rs` | whole, but ours does not look for a name that leads out of its folder |
| `T_HUD` `UpdateScoreBody`, `GetScore`, `GetAccuracy`, `GetKill`, `GetDamage`, `ResolveDistanceTraveled` | the points | `stage/tally.rs`, `stage/strides.rs` | whole |
| `T_HUD` `ToggleContainerBlocks` | begins the containers with a run | `Containers::begin` | whole |
| `Main_GI` `Arena Discord Log Player`, `Arena Discord Log Started`, `ArenaGamemodeSGO To Struct`, `Bind Nakama On Disconnect`, `Cache Workshop List`, `Check Launch Parameters`, `Check New Ranked Playlists`, `Check Recieved Message`, `Clear Active Advanced Combobox Dropdows`, `ClearExtraInfo`, `Convert IP to HEX`, `ConvertSensScale`, `CreateBotGlobalDynM`, `CreateHUDs`, `EndInitialLoading`, `Error`, `ExportScenarios`, `Find HUD Settings By Name`, `ForceRefreshScenarios`, `Get Blocks Material`, `Get Cached Workshop List`, `Get Ranked Scenario Range`, `Get Routine Loading Scenario Tab`, `Get Scenarios From Ranked Playlist Scenarios Object`, `Get Thumbnail URL`, `GetAuthTicketCompleted`, `GetAuthTicketPF`, `GetDiscordInPlayDetails`, `GetDiscordInitialized`, `GetIntArrayAverage`, `GetLevelFromExperience`, `GetOrCreateDiscordObject`, `GetSensitivityCM/360`, `GetSteamStatus`, `Get_Auth_Ticket_Timeout`, `Global Mat Struct To Textures`, `HandleNetworkError`, `HandleTravelError`, `InitPartySystem`, `InitializeDiscordCustom`, `InitiateRichPresence`, `InviteToParty`, `IsInLobby`, `JsonObjectArrayToRankedScenarios`, `KickPlayer`, `LeaveParty`, `Lerp 3 Colors`, `Load Arena Server Config`, `Load Player Statistics`, `Load Scenarios Nakama`, `LoadGameInfo`, `LoadNextPage`, `LoadScenarios`, `LoadScenariosInfo`, `LoadSteamUserInfo`, `LobbyChatUpdate_Event_N`, `LobbyDataUpdate_Event_N`, `LobbyGameCreated_Event_N`, `Login With Nakama`, `MakeSteamServerTags`, `MakeUpdateUserData`, `Nakama Retry Login`, `Nakama_Client_Disconnected`, `OnCallback`, `OnError`, `OnFailure`, `OnKicked`, `OnMenuLevelLoaded`, `OnPlayerJoined`, `OnPlayerLeft`, `OnPlayfabLoadScenarioFailed`, `OnSuccess`, `PartyInviteJoin`, `PartyInviteNotification`, `PartyJoined`, `Print Ranked Playlist`, `PrintChallenge`, `PrintCurrentRoutine`, `PrintRankedScenario`, `ReceiveInit`, `ReceiveShutdown`, `ReloadScenarios`, `Reset Load Scenarios`, `ResetCreateHUDs`, `ResetEndInitialLoading`, `ResetPage`, `Reset_ME_HUD_Creation`, `Routine Toggle Favourite`, `Scenario Toggle Favourite`, `Server Travel Party Members`, `Start Checking Launch Parameters`, `Stop Scenario Time Tracking`, `String Array To Upper`, `StringToLower`, `UnlockACH`, `Update Arena Statistics`, `Update Login Status`, `Update Nakama Player Data`, `Update Nakama Player Storages`, `Update Recently Played Scenarios`, `UpdateBotPreviewCapture`, `UpdateChallenges`, `UpdateDiscordRPC`, `UpdateLobby`, `UpdateRichPresence`, `UpdateWorkshopUpdate`, `Find HUD Settings By Name` | the server, Steam, Discord, parties, lists of scenarios, statistics and menus. `OnSuccess`, `OnError` and `OnCallback` are the answers to these, and the code of `LoadScenario` stands among them | - | sets nothing that a Blueprint reads which plays, and moves nothing |
| `T_HUD` `Find HUD Settings By Name`, `Cancel Initial Countdown Timer`, `ClosePauseMenu`, `Construct`, `Convert Sens To CM/360`, `Find HUD Settings By Name`, `Get Current Routine Scenario Data`, `Get Default HUD Settings`, `Get Elapsed Seconds`, `Get Elements Map`, `Get Ranked Leaderboard Name`, `Get Real Time Elapsed Seconds`, `Get Sensitivity CM/360 And FOV`, `Get Smart Restart Delay Bar Progress`, `Get Smart Restart Delay Bar Visibility`, `GetAimingTime`, `GetCurrentAmmo`, `GetLastTBK`, `GetLastTTK`, `GetScenarioName`, `GetSystemTime`, `GetTimerTime`, `Get_Countdown_Text`, `Int Array Average`, `IsPauseMenuOpen?`, `OnPreviewKeyDown`, `OnPreviewMouseButtonDown`, `OpenPauseMenu`, `Pause / Unpause Countdown Timer`, `Pause / Unpause Real Time Seconds`, `PauseTimer`, `PreConstruct`, `Reset Best Highscore Bars`, `Reset Time Elapsed Variables`, `SavePresetStats`, `SaveRoutineScenarioStats`, `SaveScenarioStats`, `ScorePenaltyAnim`, `Show Auto Fire Popup`, `Smart Restart Load Override`, `Smart Restart Restart Session`, `Start Movement Penalty Timer`, `String To Int Array`, `Toggle Character Changed Animation`, `UnPauseTimer`, `Update Best Highscore Bars`, `Update Current Scenario Highscore Highscore Bar`, `Update Current Scenario Highscore Smart Restart`, `Update Current Session Scores`, `Update HUD From Settings`, `Update Move To Score Extra Points`, `Update Pause Menu Smart Restart`, `UpdatePauseMenu`, `UpdatePressToStart` | the screen, menus, the pause, settings and statistics | - | sets nothing that a Blueprint reads which plays, and moves nothing |
| `Aimbeast_Functions_Lib` `Date Time To String`, `Decode JSON String`, `Find Ranked Playlist Difficulty Color From Routine Data`, `Float To Fixed`, `Get All Training Streaks`, `Get Config Training Data Settings`, `Get Current OS Date`, `Get Current Training Streak Amount`, `Get Nakama Client`, `Get Nakama Realtime Client`, `Get Nakama Session`, `Get Rank Data From Name`, `Get Rank From Index`, `Get Ranked Data From Routine`, `Get Ranked Has Only One Difficulty`, `Get Ranked Playlist Display Name`, `Get Steam Cache Folder`, `Get Week Training Data`, `Get Year Training Data`, `Is Steam Id Verified`, `Playing Offline?`, `Save Scenario To Training Streak`, `Seconds To Duration`, `Set FPS Limit`, `Timespan To Duration Text`, `Update Config Training Data Settings` | ranks, streaks, dates, texts and the server | - | sets nothing that a Blueprint reads which plays, and moves nothing |
| `LaunchPad` 856 to 6867 | throws whoever begins to touch it, by one of two formulas after the version of the map (`Main_GI` 61210) | `zone/read.rs` `thrower`, `zones/doors.rs` `toss` | whole |
| `LaunchPad` `Can Launch Trainer Player?` | not before the start of a run | docs/porting-followup.md 2797, `Run::thaw` | whole |
| `LaunchPad` 15 to 855, 3654 to 5889, `Blink`, `UpdateArrowVisibility` | arrows and colours | - | only shown |
| `Teleporter` 15 to 4947, `GetRandomPortalID`, `Refresh Teleporter` | closes and opens teleporters, draws the way out and takes characters there | `zone/read.rs` `ways_out`, `zones/doors.rs` | whole |
| `AB_Bot_Controller` | remembers the bot and where it goes, and runs a tree without tasks (`AB_Bot_BT`) | - | whole: nothing to follow |
| `AB_M_BOT` `Get Wall Detection Vectors` 7586 | places to look from | - | nothing calls it |
| `AB_M_BOT` `GetDirectionFromMap` 6880, `CheckIfOnlyOneDirectionIs >0` 7169 | direction of a leap or a blink | `choose_way` in `bursts.json` | whole after A3 and A4 |
| `Aimbeast_Functions_Lib` `Load Bots & Additional Weapons Data From Scenario` 860 | reads the bots of a scenario, and refuses the scenario if a file is missing | `play/needs.rs`, `play.rs`, `read/bots.rs` | whole |
| `Aimbeast_Functions_Lib`, all but the three `Load ...` functions | ranks, streaks, dates, texts of times and the server | - | does not affect play |
| `T_HUD` `ReloadScenario` 3826, `StartSession` 5652, `RestartSession` 7118, `StartSessionTimer` 10810, `UpdateTimer` 12231, `ResetTimer` 14212, `StopTimer` 14241, `TimeBonus` 26349, `TimePenalty` 27472 | the time of a run: when it begins, how it is read, what changes it and when it ends | `stage/clock.rs` | whole for a run of a scenario (`Is Challenge?`), without pauses and without a countdown |
| `T_HUD` `EndSession` 8777 to 9195 | the end of a run. After that only shown, saved and sent | `Stage::end_session` | whole |
| `T_HUD` `UpdateScoreBonus` 432, `UpdateScoreKill` 2202, `UpdateScoreHeadshot` 2778, `CalculateScore` 24298 | the points | `stage/tally.rs` | whole after S1 and S2 |
| `T_HUD` `UpdateCurrentScoreFormulas` 17464, `UpdateEndTab` 23708, `KillPopupAnim`, `UpdateWeapon` 8483 | texts of the score and the weapon | - | only shown |
| `T_HUD` `InitRandomizer` 656, `StopRandomizer` 2597, `UpdateRandomizer` 2935, `RandomizerGetNoiseValue` | changes the sensitivity of the mouse all the time | docs/app.md 1045 | a setting of the player, not of a scenario |
| `T_HUD` `UpdateScorePenalty` 47388, `ApplyWeaponReloadPenalty` 48403 | takes points away, never below 0 | `Tally::heed` | whole |
| `T_HUD` `Update Stats Over Time` 47541, `Clear Stats Over Time` 48210, `UpdateFPS`, `Update Pause Timespan Offset` 47240 | the curves of the end screen, frames per second, pauses | - | only shown, and runs have no pauses |
| `T_HUD` `UpdateScoringSystemConfig` 39084, `MovementBasedLRScoringTimer` 40457, `StartScoringTimers` 41502, `StopScoringTimers` 42096, `ConditionalMovementScoringTimer` 42181, `MovementBasedFBScoringTimer` 42661, `CMCheckTimer` 43705, `MovementPenaltyScoringTimer` 48615, `MovementPenaltyTimer` 49998, `Start` and `Stop Movement Penalty Timer` | points for how the player moves | `stage/strides.rs` | whole |
| `T_HUD` `UpdateScoringExtraUI`, `UpdateLRBar`, `UpdateFBBar`, `HideHUD`, `Damage Taken Anim`, `Refresh HUD`, `UpdateHUD`, `UpdateCrosshair`, `DefaultHUD`, `UpdateStats`, `Get ...`, `Update ... Highscore ...`, `Save ...`, menus and animations | what the screen shows and what the game saves | - | only shown |
| `T_HUD` `Start Initial Countdown Timer`, `Countdown Timer Ended`, `Update Smart Restart`, `Smart Restart ...` | a countdown before a run and a restart by the score | - | settings of the player, off here |
