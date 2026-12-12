# Works Gallery

Import `Works-Gallery.ocworld` through **Worlds → Import** in the updated build. The world opens in Creative flight. Walk or fly straight ahead through seven rows. The signs face the entrance. Items in slots 1–5 let you compare the pickaxe, rod, torch, sensor and bench. Slot 9 shows the empty hand.

## What to try

- Look down into the crusher and watch the moving jaw. Compare it with the drive on the outside. Follow the first row to the arc furnace and belt ejector. The ejector has a short supply of iron at load.
- Check the battery beside the datacenter. Its five bars follow actual charge from a dedicated solar panel. The reactor, gas turbines and underfloor wiring power the other displays.
- In row five, open the Logic Bench and run **Only when ready**. Both inputs start high. Turn either one off to watch X go dark. The other sensor modes are behind the bench area. The chest at the right end holds the loose samples.
- Look for cattle in the fenced paddock and the tractor working the field behind the last row.

The exhibits use ordinary game rules. Supplies and output space are finite. Reimport a fresh copy to reset the scene. The two labs have no project because Creative already unlocks the research tree. The fishing platform shows the net over a lined pool. Fish populations require a fishing ground. The Fish House has its own fish supply.

## Industrial review

I judged each asset by its silhouette at a distance, its material and moving parts up close, and how easily its icon can be matched to the placed machine. Where a large model became muddy at hotbar size, the icon keeps the most recognizable parts. Surface changes reuse the existing texture pack.

| Exhibit | Judgment and changes |
| --- | --- |
| Crusher | The hopper read well, but its motion was hard to explain. A jaw now closes against a fixed jaw, with synchronized drive spokes and a visible outlet. |
| Town Depot | The stepped roof looked like stacked cargo. A pitched teal roof, brass ridge, timber posts, shutters and awning distinguish the depot from a storage box. |
| Chip Fab | The cabinet hid the process. Glazing, paired filter fans, a supported duct and a moving scan light give it a cleanroom identity. |
| Datacenter | The old box was too close to the fab. Distinct rack banks, roof fans and cycling status lights show the cooling and compute load. |
| AI Lab | The stepped top was hard to identify. Copper posts surround a suspended core. While researching, the core rotates and three small markers orbit it. |
| Weather Station | Two cups lacked arms. The three cups now rotate as one connected assembly above the louvred housing, vane and rain collector. |
| Nuclear Reactor | The dome worked well. A hatch wheel, coolant cap and mounted indicator add scale. The icon preserves the dome and hazard stripe. |
| Accumulator | The casing gave little information about stored energy. Five segments show actual charge, with distinct terminals above. |
| Gas Plant | The old vessels blended into the other plants. A horizontal drum with brass bands sits in front of two towers. A working flare indicates activity. |
| Centrifuge | The old icon depicted another layout. Four spindle caps, supported links and a matching four-column icon now agree. |
| Electrolyser | The vessels looked suspended. Each now sits on the base, with contrasting tank finishes and a running indicator. |
| Chemical Plant | The tank needed a functional connection. A feed pipe, teal collars and rotating agitator identify the mixing stage. |
| Cracker | The heater needed a stronger profile. Round pipework and supported stacks frame a hot strip. |
| Refinery | Three distinct column heights, stepped fittings and a working flare make the distillation train readable above the pipework. |
| Research Center | An opaque drum concealed the existing moving prism. The open frame exposes the mechanism and carries through to the icon. Walls, deck and dome each have a texture made for their shape: windows above the ports, a plain floor, a ribbed shell with one skylight. |
| Assembler | The articulated arm was already strong. A header and controls frame the work area without hiding it. The icon follows the placed machine across tiers. |
| Arc Furnace | The electrodes, plasma and sparks already conveyed the work clearly. A brass hoop emphasizes the vessel rim. The icon keeps the electrode silhouette. |
| Power poles | Round insulators give the crossarms a clearer cable attachment. Mk1–4 retain their tier marks. The long-distance lattice tower remains distinctive. |
| Silo | A tapered collar, hatch, ladder and panel give the cylinder scale. The simplified icon avoids bands drawing through the vessel. |
| Belt Ejector | Kept the existing outlet, indicator, physical item drop and matching icon. The exhibit faces its mouth toward the aisle. |

## Recent additions

| Asset | Judgment and changes |
| --- | --- |
| Logic Bench | Added contrasting traces on a dark work mat. Kept the lettered posts, lamps and real puzzle feedback. The small icon keeps just two posts and a trace. |
| Sensor, splitter, merger and power breaker | Kept the mode symbols, direction arrows and switch geometry. These already convey function without decorative motion. |
| Mill | The runner stone now turns while milling. Its grain texture makes rotation visible from above. |
| Grain Silo | A conical roof and ladder distinguish a grain bin from the industrial silo. |
| Dairy | Reattached fittings, added paired vat collars and animated the agitator. |
| Abattoir | The shutter, contrasting roof band and chiller fan communicate processing and cold storage. |
| Fish House | Glazing breaks up the front wall while keeping the roof and fish counter recognizable. |
| Farm Depot and sprinkler | Kept the tractor bay, working vehicle, rotating sprinkler and water cues. The moving parts already identify the task. |
| Grow Light and Greenhouse Heater | Kept the hanging light and vented heater. Their different silhouettes and light colours separate them at small sizes. |
| Pasture Gate and Wood Fence | Kept the trough, rails and timber surfaces. The enclosed paddock shows how the pieces connect. |
| Fishing rod and platform | Kept the curved rod, float, net and cast. Adjusted the first-person grip and lowered the rod to keep it inside the player while looking up. |
| Wheat, soybeans, potatoes and straw | Kept the sheaf, pods, tubers and tied bale. Each is identifiable by outline. |
| Flour, bran, vegetable oil and vegetable protein | Kept the sack, bowl, bottle and tray. Distinct containers separate similarly coloured ingredients. |
| Milk, eggs, wool, manure and wood ash | Kept the churn, egg tray, tied roll, fork and bucket. The props clarify materials that are ambiguous by colour. |
| Cattle, sheep, pig and chicken crates | Kept the visible animal heads and consistent wooden frames. |
| Cheese, butter and whey | Kept the wheel and wedge, plated block and barrel. The silhouettes distinguish the dairy products. |
| Beef, mutton, pork, chicken, animal fat and bone meal | Kept the different cuts and bones, rendered fat bowl and meal sack. |
| Lye barrel | Kept the dark external cage and contrasting liquid to avoid confusing it with whey. |
| White fish, oily fish, fillet, fish oil and fishmeal | Kept the broad and slender species profiles, cut fillets and separate containers for processed products. |

## Player

The shared first- and third-person hand has a padded palm, split knuckle guards, an opposing thumb and three segments per finger. Fingers close progressively during a bare-handed strike. The two wrists mirror the grip, with a different resting pose for carrying an item. The avatar also has paired visor optics, cheek guards, chest vents and boot plates.

## Rebuilding the save

Run `cargo test works_gallery -- --ignored --nocapture` from the repository root. The test verifies the exhibits, item insertion, cattle and the AND puzzle, then writes `artifacts/Works.raw`. Compress the raw bytes with gzip and name the result `Works-Gallery.ocworld`. With current web bindings, run `node scripts/inspect-save.mjs artifacts/Works-Gallery.ocworld` to check the export.
