# Homecoming | visual decision

**Choose a fictional south Adriatic island in early summer 2006.** Give Mira a sun-faded apricot shirt, a dark bob and a visible hair tie. Let her be the only moving patch of that colour against the white ferry. At night the same silhouette steps out of lantern light. If the player recognises her before she speaks, the design works.

[Open the comparison board](review.html) · [Ferry](ferry-study.md) · [Cast](cast-study.md) · [Materials and sound](materials-sound.md) · [Rust audit](rust-audit.md)

## Two directions

**A. Šipan and Lopud, with sculpted faces and quiet surfaces.** Take the sheltered bay, cultivated slopes and small groups of tile roofs from [Suđurađ](https://commons.wikimedia.org/wiki/File:Su%C4%91ura%C4%91.JPG). [Line 807](https://www.jadrolinija.hr/en/travel/dubrovnik_-_kolocep_-_lopud_-_sudjuradj_sipan) links several islands by passenger ship. A seller who remembers two children and a deckhand who recognises the family make sense on this run. Keep the broad grass and wind inland, dry it towards limestone walls, and cluster pines, olives and vines around gardens. The quieter the shore, the clearer the bell. This is my pick.

**B. Antiparos, with graphic white planes and sharper shadows.** The [short vehicle shuttle](https://antiparos.gr/en/transportation/) gives a convincing rush of arrivals, a ramp and a queue. Flat roofs make a better escape course. The [Greek village preview](https://www.fab.com/listings/d96f3d38-8558-438e-abfe-9390976f7c6c) shows how quickly blue trim and white walls dominate. This would need a drier skyline, new foliage and a different boarding scene. Vehicle traffic competes with the first conversation. Keep this as a separate option.

2006 puts the childhood crossing in 1999. The cassette is a family recording made then. Use a dated print, a basic mobile and a paper ticket. Account for the phone when Mira disappears. Keep dates, names and language open until a local reader checks the setting. The impossible water drop belongs to the mystery.

## What the player sees

![Early ImageGen composition study, not an engine capture](early-study.png)

This study was already running before research finished. It asks whether the same landmark can connect a face, a landing and a submerged route. Keep the framing. Correct the photo to show both children, replace the clip with the story hair tie, and align the submerged flight with the dry steps. The illustrated gangway needs a clear landing. The concept invents a steep rocky coast. [The actual build](../../../island/media/recovery-coast.png) has a shallow shelf. These dimensions are proposed test values, not measurements of the image or ship.

| View | Camera and layout in metres | What should read without a prompt |
| --- | --- | --- |
| Bench | Seated eyes 1.15 above deck, Mira about 1.4 away, rail top 1.05, bench seat 0.45. Stand to the existing 1.75. | Put the beacon beyond her pointing hand, clear of the canopy post. Keep a walking lane behind her. Looking away never moves the camera. |
| Quay | Start with a 1.4 wide side gate, 3 long bridge and 0.2 deck offset. Leave 2 clear on shore. Stall 6 away, paired green shutters 35 uphill. | Deckhand opens the way after tie-up. See where you came from and where Mira runs. Put cargo behind the stall. |
| Cove | Same 1.75 eye, lens and rock at noon and night. First three submerged treads in clear shallows. Turn after the first landing behind a rock lip. | From shore, identify a chipped tread, forked pine and arch. Hide the lower roofs in deep water and behind the lip. No dive required. |
| Night | Trial street 6 below sea level, 36 risers of about 0.167 with 0.30 treads in three flights. Keep one roof low enough to reach from the garden. | Reveal the street only at the crest. The gate, culvert and higher return path must fit in one turn. Foam climbs the same steps. Leave the rescue skiff afloat outside the sill. |

## Build the family’s street once

Use a cool storage room below the living space, timber beams and upstairs bedrooms as in [Telašćica’s account](https://pp-telascica.hr/construction/?lang=en). Borrow the outdoor stair and walled garden from [regional construction examples](https://www.gastrozagora.com/en/family-estate/construction). These are regional analogues. Give Grandma a flat wash terrace beside a pitched roof so two people can sit and knock on the boards. Make that terrace the safe route home. Repeat its distinctive repaired lintel below the waterline on an older house.

Make a 3 m wall bay, corner, shuttered opening, door, garden cap, stair with landing, tiled eave and terrace slab. Use limewash over stone, dark green timber and dull red tile. Reserve crisp detail for hands, faces and touched edges. Put salt crust below the high-water line and algae in joints. Keep the underwater district inhabited with a dry lamp shelf, mended shutters and a chair pulled up to a table. Avoid a uniform ruin filter.

## What to pay for

| Decision | First deliverable | Stop if |
| --- | --- | --- |
| Make the ship, house and cove together | Side gate, bench, partial hull, quay and one street bay. The same stair and skiff in both water states. | The player slips at docking, sees water inside the hull or sees the town before the reveal. |
| Commission one character pilot after review | Mira with editable rig and a ten-second listen, turn, point and interrupted laugh. Match first-person arms, photo and bag to her scale. Seller and fisher need distinct faces next. | Eyes drift, elbow floats, speech cannot stop mid-line or the face only works in a beauty render. |
| Try free materials and scratch motion first | [Plaster 002](https://ambientcg.com/view?id=Plaster002) and [Tiles 143](https://ambientcg.com/view?id=Tiles143) as [CC0](https://docs.ambientcg.com/license/) starting maps. [Mixamo](https://helpx.adobe.com/creative-cloud/faq/mixamo-faq.html) for timing. | The maps overpower the face, the gait slides or terms conflict with packaging. |
| Record the clues | Same two taps on dry terrace boards and through wet masonry. Record tape controls, bag, coin, orange and shoes. Source engine and harbour only after audition. | Engine masks Mira, the bell gives away the route too early or the escape depends on hearing. |

Spend now $0. The linked store prices are leads. A custom rig, animation cleanup, vessel and voices remain unquoted. A cheap boat cannot settle those costs.

## Production order after visual review

1. **Scale.** In a separate test scene, use metre units and simple bodies. Check the four views at normal and wide FOV. Walk the deck, side gate, stair and both race routes backwards. Save a matching camera pair at the cove.
2. **Performance.** Use one Blender master rig, named actions and hand, rail and bag anchors. Export baked glTF clips with a neutral pose and a separate face test. Inspect joint axes, root drift, morph names, materials and bounds. Record scratch lines with pauses. Test looking away, interrupting, silent responses and rejoining. Only then price the remaining clips.
3. **Water.** Start with two stable states behind the ridge. Keep a single physical staircase. Animate residual runoff and a local surge after the reveal. If the ocean still draws across the town, solve the mask before building more streets.
4. **First playable.** Finish the crossing through the orange exchange. Then add the race, shore option, house, taps, lantern walk, school gate, high route and rescue. Bake the catch result, race result and photo state into chapter saves. Restore before the surge on failure. Successful rescue ends with the fisher’s question.
5. **Measure.** Compare the same release build, hardware, resolution and quality on an empty route and each added layer. Capture median and 95th-percentile frame time, peak memory, first-load time and worst crossing hitch. Test a fresh player with sound muted and another who ignores Mira. Ask them to identify her, locate the house and retrace the stairs. No performance results yet.

## Image credits

The board uses unmodified [Mb postira.jpg](https://commons.wikimedia.org/wiki/File:Mb_postira.jpg) by Janbors10, [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), and [Suđurađ.JPG](https://commons.wikimedia.org/wiki/File:Su%C4%91ura%C4%91.JPG) by August Dominus, [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). CSS crops the display. The files retain their own licenses. Fab previews load from the publishers online and are for comparison only. No reference image is a runtime asset.
