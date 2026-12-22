# RETUBED settings

RETUBED adds four pages to the ConfiguR menu in VendOS. They are the last four buttons in the list on the left. Every setting that touches the picture in the headset starts at the Quest game's own value.

You can also edit or safely reset all of these settings from the **Graphics** page in the RETUBED launcher before starting the game (this only modifies `recomp_settings.json` and never touches your saves or Vault). If high graphics or display settings prevent the game from starting, choose **Play (Safe Graphics)** from the Play menu (or pass `-pcvr-safe-graphics`) to launch with safe Quest defaults and Borderless Windowed for one session. After two consecutive failed starts with custom graphics or display settings, the game automatically resets those settings to safe defaults on the next boot without touching your saves.

Back to the [front page](../README.md).

## RETUBED Desktop

The desktop window.

<!-- gameplay: clips for the web page (left out of the copy inside the zip) -->
<p align="center">
  <img src="media/configur-recomp.webp" alt="The RETUBED Desktop page of ConfiguR with its default values" width="800">
</p>
<!-- /gameplay -->

| Setting | Default | What it does |
|---|---|---|
| Mirror Eye | Right Eye | Which eye the desktop window shows. Not used while the spectator camera is on. |
| Window Mode | Borderless Windowed | Full Screen, Borderless Windowed, or Windowed. |
| Resolution | Display dependent | The size of the desktop window or screen mode. |
| Refresh Rate | Display dependent | The refresh rate of the screen mode. |
| VSync | On | Ties the desktop window to the monitor's refresh rate and prevents screen tearing. |

## RETUBED Spectator

A separate camera for recording and streaming. It is off by default as it can reduce performance on lower end hardware. The picture shows it turned on, with everything else at its default. **None of the post-processing effects are visible in-headset, only to the spectator camera.**

<!-- gameplay: clips for the web page (left out of the copy inside the zip) -->
<p align="center">
  <img src="media/configur-recomp-spectator.webp" alt="The RETUBED Spectator page of ConfiguR with the camera on and default values" width="800">
</p>
<!-- /gameplay -->

| Setting | Default | What it does |
|---|---|---|
| Spectator Camera | Off | Turns the spectator camera on. |
| Smoothness | 30 | How much the camera smooths out head movement. |
| FOV | 75 | The camera's field of view. |
| Eye | Right Eye | Where the camera sits: left eye, centered, or right eye. |
| Lens | Barrel | A straight (rectilinear) lens or a barrel lens, like an action camera. |
| Barrel Strength | 5 | How strong the barrel lens is. |
| Frame Cap | 60 FPS | The most frames per second the camera draws. Lower will improve in-headset performance. |
| Render Res | 1080p | Caps the spectator camera's render height (`720p`, `1080p`, `1440p`, `4K`, or `Native`). Never upscales above your window size, avoiding full 4K/8K render overhead on high-DPI monitors. |
| Spectator AA | Off | Spectator camera anti-aliasing (`Off`, `2x`, or `Match VR`). `Off` skips the MSAA resolve target and blit for lower GPU cost. |
| Spectator Preview | Off | A live preview panel of the camera (not visible to the spectator cam). |
| Motion Blur | Off | Off, Low, or High. |
| Bloom | Off | Subtle glow around bright lights. |
| Chromatic Aberration | Off | Color fringes toward the edges of the picture. |
| Film Grain | Off | A light film noise over the picture. |
| Depth of Field | Off | Blurs what is out of focus. |
| Camera Shake | Off | Adds shake to the camera on nearby gunfire or explosion events. |
| Screen Effects | On | The game's own overlays in the spectator picture, such as the yellow mustard when you get shot. |

## RETUBED Graphics

Picture quality in the headset. Every default is marked "Quest" on the page, and **Reset to Quest Defaults** puts them all back.

<!-- gameplay: clips for the web page (left out of the copy inside the zip) -->
<p align="center">
  <img src="media/configur-recomp-graphics.webp" alt="The RETUBED Graphics page of ConfiguR with its default values" width="800">
</p>
<!-- /gameplay -->

| Setting | Default | What it does |
|---|---|---|
| LOD Distance | Quest (1x) | How far away objects keep their detailed models, up to 8x. |
| Render Scale | Quest (1.0x) | Multiplier for the render resolution. |
| Anti-Aliasing | Quest (2x MSAA) | Off, 2x, 4x, or 8x MSAA. |
| Anisotropic Filtering | Quest (Per Texture) | Fixes blurry textures at sharp angles (sets 16x global limits when Forced On). |
| Texture Quality | Full Res | Half, Quarter, or Eighth Res uses smaller textures and less graphics memory. |
| Foveated Rendering | Off | Lowers the resolution toward the edges of the view. |
| Foveation Follows Eyes | On | With an eye-tracking headset, the sharp area follows where you look. |
| HDR Precision | Quest (32-bit) | 64-bit HDR buffer eliminates banding in dark scenes with zero shader variant changes. |
| Color LUT | Quest (32) | 64x64x64 color grading LUT for smoother tonemapping gradients. |
| Mesh Detail | Quest (1.0) | Lowers Unity's global `meshLodThreshold` (High 0.5, Ultra 0.25, Max 0.0) to hold higher mesh detail longer. |
| Per-Object Lights | Quest (4) | Increases URP per-object additional lights (6 or 8) within the compiled 32-light shader cap. |
| Soft Particles | Off | Enables smooth depth-faded particle intersections. |
| RT Reflections | Off | Enables realtime reflection probe updates. |
| Weapon VFX | Standard | Pooled wispy `TrailRenderer` smoke contrails on ejected spent casings (rejecting live bullets and recycled parked shells), subtle sustained-fire muzzle heat wisps, and colliding muzzle sparks (Off, Standard, or Rich). |
| Muzzle Light | Standard | Caliber-complete muzzle flash fill, secondary ejection-port flash, and CPU-raycast 1-bounce colored wall/floor lighting using a 6-light Forward+ pool (Off, Standard, or High; honors `-no-muzzle-flash`). |

Only shader-safe PCVR upgrades are exposed here; the shipped Quest Vulkan shaders do not include shadow-map or SSAO keyword variants.

## RETUBED Haptics

Mechanical weapon feedback, haptic clip controls, finger tracking, and physics pacing.

| Setting | Default | What it does |
|---|---|---|
| Weapon Haptics | On | Procedural tactile pulses for pickups/drops, slides and bolts (spring ticks, rear lock-back, forward slam), magazines, fire-mode selectors, and hammer/dry-fire clicks. |
| Trigger Clicks | On | Analog trigger wall and sear reset clicks (automatically suppressed while PSVR2 adaptive triggers are active). |
| Haptic Strength | 100% | Master gain multiplier (0%–150%) for game haptic clips, direct impulses (vest/UI ticks), and mechanical weapon pulses. |
| Haptic Mode | Auto | Auto (per controller; Frequency on Quest Touch and Steam Frame), Amp, Freq, or PCM (requires restarting when switching to PCM). |
| Haptic Rate | Frame | Frame sends continuous impulses; Hold sends fewer, longer updates. |
| Finger Tracking | Auto | Off (Quest pose), Auto (every hand with runtime joints), or Index. |
| Physics Rate | Display | Optional cap on physics step rate (72, 90, or 120 Hz) while keeping headset display refresh rate unchanged. |
| Physics Quality | High | Scoped PhysX solver boost (Quest 6/1, High 10/2, Ultra 16/3) applied only to non-jointed, non-melee bodies actively carrying or riding on another weapon. Global defaults stay at Quest PGS for throwing-knife and hinge stability. |
| Prop Carry | Balanced | Lets loose props ride on top of moving held weapons/items (Off, Balanced, or Strong), waking sleeping props and releasing naturally when tilted, swung, or tossed. |
| Contact Handling | Balanced | Source 2-style held-vs-held contact compliance and magwell approach funneling (Off, Balanced, or Soft) that bounds contact impulses, depenetration velocity, and inward cramming speed when pressing two held weapons or a magazine and firearm together. |
| Fast Loading | On | Ramps Unity's `backgroundLoadingPriority` to `High` and `asyncUploadTimeSlice` to `16 ms` during scene loads and Facility generation, keeps a persistent 64+ MB async upload ring buffer, runs a pre-fade GC pass behind the loading screen (when `GcSmoothing` is inactive), and enables Facility per-stage timing logs (`debugClock`). |
| Job Workers | Auto | Sets Unity's `JobsUtility.JobWorkerCount` (`Auto`, `Physical` for P-core / single-CCD-friendly cap up to 8, or `4 / 6 / 8 / 12`; overridable with `-pcvr-job-workers <N>`). |

## RETUBED PSVR2 (Experimental)

A fifth page. It appears only when a PlayStation VR2 headset with the PSVR2 Toolkit driver is set up. See [PSVR2 extras](CONTROLLERS.md#playstation-vr2-extras-experimental).
