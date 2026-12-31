# Candidate materials and sound

Shortlist for the first ferry-to-quay scene. These are research candidates, not approved purchases or imports. Prices are USD as shown by the listing; Fab prices vary by region and may require sign-in. Preview each listing in context before choosing.

## Sound

| Need | Candidate and preview | Price | Rights and fit |
| --- | --- | --- | --- |
| Surf bed | [Smooth Ocean Surf Loop 50ft Distance](https://www.pond5.com/sound-effects/item/49670630-smooth-ocean-surf-loop-50ft-distance), 3:35 WAV, recorded near shore | $15, individual license included | Listing marks commercial use. Suitable as a loop bed; check the audible character against a sheltered cove. Pond5's individual license permits use in a production, but not reselling or sharing the source file. |
| Surf accents | [Sea, Waves 3](https://www.pond5.com/ko/sound-effects/item/34267861-sea-waves-3), 10-second WAV; preview on item page | $2.49 | Commercial-use listing and individual license. Cheap transient layer; short and not a full ambience. |
| Harbour water | [Harbor Ambience](https://www.pond5.com/sound-effects/item/166727001-harbor-ambience), 1:33 WAV; dock water lapping | $4 | Commercial-use listing and individual license. Generic dock ambience; no assurance it sounds Mediterranean or has a clean isolated loop. |
| Engine | [Roadside Traffic - Boat Engine Running](https://artlist.io/sfx/track/roadside-traffic---boat-engine-running/137043), preview on Artlist item page | Artlist SFX subscription; current plan price not exposed on item page | Commercial subscription library. Good lead for an engine layer, but “running” does not prove a ferry start, idle, deck vibration or departure pass. Verify game distribution and subscription coverage on the current plan before licensing. |
| Stone footfall | [Footsteps Stone Single 04](https://www.pond5.com/pt/sound-effects/item/102653471-footsteps-stone-single-04), single trainer step, WAV preview | $2; also $15/month plan for 50 assets | Commercial-use listing and individual license. Only one step, and the surface is described as stone, not specifically limestone. Needs a varied walking/running set and barefoot/swim transitions. |
| Foliage foley | [Foley Session - Footsteps on Foliage](https://artlist.io/sfx/track/foley-session---footsteps-on-foliage-dry-leaves-crackling-rustling/49714), preview on Artlist | Subscription; price not shown on item page | Useful lead for dry garden leaves and rustle. Verify licensing period and game redistribution in the plan terms. Missing clothing, bag handling, crate movement, rope/net, wet steps, splashes, rail contact and player/companion handoff foley. |

Pond5 previews and listed prices can be heard/viewed from the linked item pages. Its individual license is for incorporation into a finished production, not redistribution of the raw audio; confirm the current [Pond5 license](https://www.pond5.com/legal/license) before purchase. Artlist track pages expose playable previews but do not show a dependable current SFX price. A free alternative worth cataloguing is the [Sonniss GDC bundle](https://sonniss.com/gdc-bundle-license/): $0, royalty-free commercial synchronization, no attribution, but raw sounds cannot be redistributed and bundle files have no useful per-file preview on the terms page. Check the downloaded catalog for matching surf, engine and foley before relying on it.

## Surface materials

| Need | Candidate and preview | Price | Rights and gap |
| --- | --- | --- | --- |
| Painted plaster | [ambientCG Plaster 002](https://ambientcg.com/view?id=Plaster002), inspect map previews and download sizes on page | Free | CC0, commercial use and redistribution allowed under CC0. Described as clean rough white wall, so use as a neutral base only; it does not supply salt staining, chipped limewash or island color variants. |
| Limestone / paving | [ambientCG Tiles 143](https://ambientcg.com/view?id=Tiles143), inspect map previews | Free | CC0. Tags include limestone; about 2 m × 2 m and offered in multiple resolutions. It is a rectangular tiled surface, not a weathered quay block kit or cliff mesh. Need actual local stone references and a separate cliff/step treatment. |

Both ambientCG pages offer PBR maps in 1K–8K sizes. Start with 1K or 2K for a prototype; measure memory and tiling in Rust before adopting. CC0 allows sharing source maps, but keep attribution/source records in the project inventory anyway.

## Mediterranean plants and harbour props

| Candidate | Preview and contents | Price / rights | Fit and gaps |
| --- | --- | --- | --- |
| [Greek Island Village Kit / Full Modular (505 Assets)](https://www.fab.com/listings/07142432-f555-4484-9952-8ebab07c7422) | Fab listing has images and a showcase scene. Includes caique, rowboat, harbour pier, bollards, nets, olive/cypress/lemon trees, bougainvillea, geraniums, herbs, crates and village kit. | Price is not visible in the accessible listing text; check live Fab price and license at checkout. Redistribution of source assets is governed by Fab's [standard license](https://www.fab.com/eula); do not ship source meshes as a standalone pack. | Strong prop/flora coverage and scale/collision notes, but Unreal Engine format only. Style is low-poly/stylized; no passenger ferry, rigged cast or engine integration. Test export/conversion before treating it as reusable in Rust. |
| [Stylized Mediterranean Island](https://www.fab.com/listings/d96f3d38-8558-438e-abfe-9390976f7c6c) | Fab listing images; includes 40 harbour/boat assets, 59 nature/coast assets, lime plaster, limestone rocks, olives, cypress, citrus, herbs, bougainvillea, nets and street props. Unreal and Blender formats are listed. | Price not visible in accessible listing text; confirm current price and Fab license before purchase. No standalone redistribution of source assets under the standard license. | Broader and more complete plant/rock set, with Blender source format, but the chunky painterly style may not match the desired naturalism. No ferry or rigged companion. |
| [Italian Seaside Village](https://www.fab.com/listings/7d7b25c8-a453-430a-9a56-0dc0c6ec5ab4) | Fab listing and showcase; 139+ meshes, plaster houses, boats, crates, nets, bollards, geranium/bougainvillea pots, ivy, cypress and olive. | Price not visible in accessible listing text; check checkout and license. | Good look-dev comparison, but Unreal-only and a complete town is likely more than the first scene needs. Verify modular pieces, scale, export rights and actual mesh quality in the preview before considering it. |

## Evidence still needed

1. Listen to shortlisted audio previews in-engine against a quiet and busy harbour mix; confirm loop seams, mono/stereo needs, layer separation and clean source-file download.
2. Inspect the full Fab previews and package contents, then check format/import path, polygon and texture costs, scale, collision, LODs, plant wind support, and whether listed props are editable separate meshes.
3. Compare individual objects with the [Šipan study](direction.md). Pass on full village packs. Their roofs, colours and proportions would change the location.
4. No candidate supplies the ferry deck/hull, rigged Mira, passenger ambience, village crowd voices, gull/water balance, submerged treatment, bell/knock cues or full movement foley. Those remain commission/record/prototype gaps. Do not treat a stock ambience as the finished sound direction.
