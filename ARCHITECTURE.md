# Workshop Yard architecture

The prototype is one Rust 2024 binary. [Cargo.toml](Cargo.toml) pins Bevy 0.16.1 with a reduced feature set. The `prototype` profile inherits `dev`, uses optimization level 1 and strips debug information.

## Follow a frame

[src/main.rs](src/main.rs) configures one window and initializes two resources. `Player` owns motion, look, the step accumulator and lane timing. `Session` holds UI flags, preferences and displayed measurements. The three `Startup` systems create the camera, yard and HUD independently.

Interactive `Update` runs this ordered chain.

1. `hud::buttons` in [src/hud.rs](src/hud.rs) translates changed interactions into settings, pause or reset requests, or an exit event.
2. `controls` handles focus, cursor confinement, keyboard input and accumulated mouse travel. Focus loss pauses the session. Recapture discards two frames of mouse input and waits for movement keys to be released while gravity continues.
3. `camera` interpolates between the previous and current foot positions, adds 1.65 m eye height, then applies yaw, pitch and vertical FOV. It copies the latest simulation measurements into `Session`.
4. `hud::refresh` selects the aiming dot, pause panel and F3 readouts from `Session`. Pausing skips movement while the UI and camera continue updating.

Inside `controls`, `Player::turn` consumes mouse displacement once per rendered frame. [src/look.rs](src/look.rs) retains unconsumed travel with an 8 ms smoothing time constant. F4 toggles raw input. Avoid multiplying mouse travel by frame time. Only yaw affects walking direction.

`Player::advance` accepts up to 100 ms of real time per frame, queues a jump edge until the next step and advances `Motion` in 1/60 s increments. The accumulator lives in `Player` inside `Update`. Adding a second movement step in `FixedUpdate` would double the work.

## Coordinates and collision

One unit is one metre. Y points up, the ground is at Y = 0 and the 24 × 16 m yard is centered at the origin. Spawn is (−10, 0, 5.6), facing +X. The lane timer interpolates forward crossings at X = −6 and +4 while Z stays within 1.35 m of the spawn line.

[src/motion.rs](src/motion.rs) resolves an upright 1.80 m body with a circular 0.30 m radius footprint against `Walls(Vec<Block>)`. Each step normalizes XZ movement, projects overlaps out of axis-aligned boxes, then integrates vertical motion between floor and ceiling contacts. A failed slide retains the previous horizontal position. Linear scans assume a small fixed obstacle set.

In [src/yard.rs](src/yard.rs), `solid` adds both a visible box and a collider. `box_at` adds geometry only. The boiler and crusher have separate bounds in `obstacles`. Moving either model also requires checking its bounds and the painted plinth markings.

## Static graphics

`yard::setup` builds the scene once in this order.

1. Obstacles, perimeter and [machine models](src/machines.rs) append triangles to `Yard`. `Yard::tri` computes face normals and shaded linear vertex colors.
2. [src/platform.rs](src/platform.rs) projects those triangles along the sun direction and bakes shadows, wear and lane paint into a 1536 × 1024 floor texture.
3. [src/backdrop.rs](src/backdrop.rs) appends seeded scenery with distance haze after the floor bake. The floor and combined world render as two unlit meshes. MSAA and tone mapping are off.

This trades startup work for static rendering. Moving a prop later would leave the baked shadow behind. Keep moving geometry separate and decide how its shadow should update before adding it.

## Change and verify

For a first visual edit, change a dial color in [src/machines.rs](src/machines.rs). From the project root run `cargo test --locked --profile prototype` and `cargo run --locked --profile prototype`. Walk through the doorway and face the boiler on the left. A rebuild regenerates the mesh on the next launch.

Tests live beside movement, look, lane timing, yard collision and scripted route code. [src/input_tests.rs](src/input_tests.rs) exercises the interactive chain in an isolated Bevy app without a native window or GPU.

Both capture modes open an invisible graphics window and replace interactive input with scripted updates. Run them in an empty writable directory. `--review` saves four PNGs. `--playtest` uses [src/playtest.rs](src/playtest.rs) to step the controller at a simulated 30 FPS, save 450 frames and write a route report. [TESTING.md](TESTING.md) covers the recorder and live checks. Scripted timing cannot measure desktop input latency or actual frame pacing.
