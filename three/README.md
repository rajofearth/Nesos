# Nēsos Three.js playtest

Run npm ci and npm run build from three/ with Python, Node and Rust installed.
Serve dist/ over HTTPS or localhost. The build extracts the Rust terrain
and tree placement functions from src/downs, compiles a small exporter,
and samples a 1024 m square centred at the origin. Regenerate after changes
to the landscape. The viewer uses Three.js WebGPURenderer and TSL.

WASD walks, left Shift runs, drag looks around and enables sound, M mutes.
1–7 jump to the overlook, river, ridge, grove, woodland floor, shore and aerial view.
Walking from the aerial view returns to ground level.

Run python test.py with Python Playwright and Windows Helium installed.
PLAY_URL selects a hosted site instead of localhost. The isolated browser
uses the experimental WebGPU flag. The river sample measures animation
callbacks for three seconds at 960 × 600, not physical display presentation.

This is a first-person landscape port. It omits animals, avatar, inventory,
dynamic weather, day cycle, original settings and detailed shoreline props.
Tree placement is fixed to the initial stand. The shader uses the original
tree atlas channels with simplified lighting. No splat assets are required.
