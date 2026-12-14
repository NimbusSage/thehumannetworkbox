# The Human Network Box — design spec

This is the fork plan. It turns the god sandbox into a playable
civilisation game about networks, power and human communication.

## Idea in one line

You lead a network company. You build power, lay lines, raise towers,
run exchanges and data centres, serve people, fight faults and attacks,
and grow from telegraph to orbital quantum networks. Open sandbox:
no hard win. Scores are optional and local.

**Words.** A *company* is one player's or AI's organisation, bound to one
lineage (tribe) of living people. *People* or *organisms* are the workers,
residents and customers inside towns; a company's population and served
residents come from them. The code calls an organism an *org*, so the game
keeps *company* for the organisation.

## Factions (all parts of real networks)

1. **Corporate ISP/Telco** — backbone lines, towers, exchanges. Sells
   bandwidth. Strong economy, slow to change.
2. **Hardware Vendor** — factories for routers, phones, cables, chips.
   Sells kit to everyone. Strong industry.
3. **White Hat Security** — patches faults, hunts attacks, raises trust.
   Gains when others are attacked and are helped.
4. **Black Hat Collective** — underground (PG): botnets, exploits,
   onion relays, darknet markets. Fast and rich, high risk, hunted.
5. **Community Mesh** — cheap local wireless, open access. Low cost,
   low range, high local trust.
6. **Regulator / Standards Body** — spectrum, laws, taxes, bans.
   Weak economy, strong rules power.

Each faction is a `Company` bound to one lineage. Bonuses land in
slice 2; slice 1 ships the type, the bond and the order rules.

### Deep strategy between factions

The six types are made to need each other and to clash. Every type
has a clear strength, a clear weakness, and tools to deal with the
other five. No type is the best type. The best play changes with
who is in the room and what era you are in.

| Type | Gets strong when | Gets weak when | Use on others |
|---|---|---|---|
| ISP/Telco | Many users, long backbone, steady revenue | Lines are cut, power is short, rivals are faster | Sells capacity, refuses service, sets prices |
| Hardware Vendor | Factories run, others must buy kit | Kit is blocked or too costly | Sells upgrades, embargoes a rival, keeps spares |
| White Hat | Attacks happen and help is asked for | Nothing attacks, trust is low | Patches allies, exposes attackers, guards sites |
| Black Hat | Undetected, fast, rich | White hats and regulators hunt them | Botnets, exploits, ransom, darknet trade (PG) |
| Community Mesh | Towns agree to host nodes | Range is short, money is thin | Peer-to-peer sharing, local trust, cheap cover |
| Regulator | Many players need spectrum and rules | Players ignore the rules | Spectrum fees, licences, bans, audits |

Relations are first-class state, set by both players (or by the AI
for AI companies): **ally, partner/trade pact, truce, rival, at war,
blocked/embargo**. The sim stores the relation, a trust score, and
the tick it last changed. Open hostility (raids, sabotage, botnets,
power cuts, embargoes) is legal only when the relation allows it.
A truce or alliance breaks trust if one side breaks it. The panel
shows each relation and lets you propose, accept, or break one with
one click. In multiplayer the host checks relation, ownership and
trust before it applies any hostile act.

PvP and cooperation both pay: allies share coverage and defence,
trade pacts lower prices, a shared power grid shares load, white
hats gain trust defending partners, and regulators gain fees from
licensed spectrum. Rivals and wars cost trust and invite payback.
Score counts users, revenue, trust, and kept promises — not only
conquest. There is no hard win; a strong alliance can be the win
you choose.

**Hyperscalers are a build path, not a faction.** Every company can
build data centres and, from the Cloud era on, hyperscale campuses:
huge power draw, cooling needs, massive bandwidth. They are the
late-game engine of the ISP/Telco and Hardware Vendor paths, and
anyone can race to build them. Slice 1 already lets you build them.

## GPS, satellites and space links

The sky is a network too. From Radio on, the sky holds beacons,
then satellites. Each step changes what a site can do.

- **Sky beacons (LORAN-style):** radio towers already reach far.
  Two or three beacons near a town let boats and caravans find the
  way in fog and storm. Game effect: caravans and boats move faster
  and lose less cargo near beacon towns.
- **Early satellites (Sputnik-style):** one loud signal from space.
  Game effect: a global score event; the first company to help
  launch it gains trust and may charge a small fee to all players.
- **Weather and spy satellites:** see storms early, see rival sites.
  Game effect: weather event hints arrive one tick ahead in served
  towns; a rival spy satellite is a hostile act under war only.
- **GPS constellation:** a ring of navigation satellites that hangs
  over the whole map. Game effect: precision bonus — sites build
  faster, caravans arrive on time, and scout orders reveal exact
  town people. A GPS signal can be jammed (black-hat act).
- **Telecom satellite fleet:** dishes talk to space. Game effect:
  a dish covers the whole map edge-to-edge, but with latency: every
  command through space arrives one network tick late. Strong and
  slow. Deep-space relays go further: coverage everywhere, latency
  of many ticks, and a radar look at solar storms before they hit.
- **Future eras:** laser links between satellites, a Moon relay, a
  Mars relay, and quantum-entangled uplinks with no latency at all.
  Each rung needs more power, more spectrum fees (regulator), and
  more cooling, and each rung makes the map feel smaller.

Space systems are company assets like any site: they cost treasury
and power, they can be jammed or sabotaged in war, and white hats
patch them. `satellite_dish` is the first step, in slice 2.

### Slice 4 (done small): ground GPS and space relay sites

Slice 4 adds four ground sites to the build catalog, for every
company. They are ground control sites. They stand in for a sky
fleet. There is no satellite object in the sky yet, no line of
sight from orbit, and no fog of war yet. Coverage is still a flat
range in tiles from the ground site.

- `gps_ground_station` — cost 90, power 4, bandwidth 30, range 45.
  Gives GPS precision 40.
- `satellite_uplink` — cost 140, power 6, bandwidth 70, range 60.
  Gives precision 20, delay 60 ms, bandwidth times 5/4, income 5.
- `orbital_relay` — cost 220, power 10, bandwidth 130, range 90.
  Gives precision 20, delay 80 ms, bandwidth times 3/2, income 15.
- `deep_space_relay` — cost 360, power 16, bandwidth 240, range 140.
  Gives precision 20, delay 200 ms, bandwidth times 3/2, income 30.

Precision is capped at 100. It cuts each site fault chance and
adds score. Delay is a modelled number for the panel (base 40 ms,
plus the space steps). It is not a real per-packet delay. Commands
do not arrive late. AI companies pick these sites when they are
rich and established (GPS at 3 sites, uplink at 5, orbital at 6,
deep-space at 8, each with a treasury gate). The web panel shows
badges for each site, the precision number, and the delay when it
is past base. Map art reuses the radio tower, dish, and spaceport
drawings. Map words reuse the satellite dish word in all languages;
the network panel shows the exact catalog names from the sim.

Not built: satellite objects in the sky, orbit paths, line of
sight from orbit, fog of war reveal, jamming as a separate act,
and per-packet delay. Those stay design goals above.

## Eras (network ladder over the old 45-step ladder)

The `Era` enum and order stay (every gate in the sim uses them).
Only the shown names and discovery flavour change.

| Old step | New name | Needs (flavour) |
|---|---|---|
| PreStone | Signal Fires | foraging |
| Stone | Battery & Wire | fire, stone_tools, shelter |
| Bronze | Telegraph | smelting, agriculture, pottery |
| Iron | Telephone | ironworking |
| Classical | Radio | alphabet, law_code |
| Medieval | Television | feudalism |
| Renaissance | Mainframe | printing_press |
| Industrial | Packet Networks | steam_engine, railroad, factory |
| Modern | Early Internet | electricity, internal_combustion, antibiotics |
| Information | World Wide Web | computer, internet, satellite |
| Atomic | Mobile & Broadband | nuclear_fission, radio, rocketry |
| Space | Cloud & Streaming | spaceflight, satellite_network, telescopes |
| Digital | Fibre & 5G | microchip, mobile, cloud |
| Quantum | Mesh Everything | quantum_compute, crypto, entanglement |
| Solar | Orbital Networks | (later steps keep their gates) |

The rest of the ladder keeps its cosmic arc with a network word:

| Step | Name | Step | Name |
|---|---|---|---|
| Fusion | Fusion Grid | Stellar | Stellar Network |
| Genetic | Gene Network | Nebular | Nebular Cloud |
| Orbital | Orbital Ring | Universal | Universal Net |
| Lunar | Lunar Relay | Multiverse | Multiverse Mesh |
| Martian | Mars Relay | Transcendent | Transcendent Signal |
| Cyber | Cybernet | Eldritch | Eldritch Transmission |
| Neural | Neural Mesh | Voidborn | Voidborn |
| Posthuman | Post-Human Net | Chronal | Chronal Relay |
| Interstellar | Interstellar Link | Akashic | Akashic Archive |
| Singularity | Singularity Core | Entropic | Entropic Noise |
| Galactic | Galactic Backbone | Oneiric | Oneiric Dreamnet |
| Dyson | Dyson Swarm | Mythic | Mythic Lore |
| Kardashev2 | Kardashev II | Demiurge | Demiurge |
| Kardashev3 | Kardashev III | Pantheon | Pantheon |
| | | Omega | Omega Point |
| | | Rebirth | Rebirth |

Calls: `EraTribe` accepts the shown name or the stable era id. Old
ids (`bronze`, `fusion`, ...) keep working through `Era::id()`, so a
rename never breaks a save or a link.

## Control model (Empire Earth style, two levels)

- **Direct (units):** select people of your company, right-click a
  point to move there (sets an intent), right-click a person to
  follow/meet, right-click ground to work. Orders only affect your
  own lineage. The sim checks ownership every time.
- **Civ level (orders):** for your whole company: `expand` (grow
  coverage), `defend` (guard sites), `trade` (sell capacity),
  `research` (learn fast), `fortify/harden`, `explore` (scout).
  These reuse the directive system the AI already obeys.

God tools stay only as **admin** tools (host, password, public log).

## Core loop

Build power → build exchange/tower → connect settlements → earn
revenue per connected person → build data centres, then hyperscale
campuses → research next era → defend against storms, faults,
overload and attacks → specialise your company.

Slice 2 adds: power grid load, bandwidth/coverage per settlement,
packet routes on roads, security incidents, spectrum (regulator),
onion/darknet layer (PG), leaderboard scores, defeat → refound.

Defeat rule: if your company has no living people and no site,
you may **refound** (found a new company of the same type) at a
cost. Open sandbox, no hard win; scores are local and optional.

## Multiplayer (slice 3, done small)

The host runs the native server and shares one link. The link looks
like this: `?room=ABC123&host=host:port`. The host part is the game
server address. It may be a name or an IP with a port. The page only
takes a plain `host:port` value, with no scheme and no path.

Make a room in the Network panel, or call `POST /room`. The creator
is the host and gets player `p1`. Send the link to friends. Each
friend who opens the link joins as `p2`, `p3`, and so on. Each joiner
gets a private token. The token lives in tab storage only. The server
never trusts the `player` field in a command. It writes `player`
from the token. So a forged body cannot act as another player.

An optional password locks the room. Ten wrong guesses close the
room to new joins. The host can make a fresh room.

God tools and `add_ai_company` need the host token. Members can
found, order, build, refound, set relations, and do legal hostile
acts for their own company only. Admin use is written to the public
admin log, as before.

Server flags: `THB_ROOMS=1 THB_SANDBOX=1 PORT=8000 simulation-rs`.
The sandbox routes only open when rooms are on or sandbox is on.
When rooms are off, the old local flow is unchanged.

Limits, told plain: one server runs one world. A room code is a gate
on that world, not a second world. Play needs a host that friends
can reach. There is no public relay in this slice. TLS (secure web
transport) is the host operator job for a public name.

Checked live: create room, join with no password, join with a wrong
password, join with the right password, command with no token,
command with a forged `player`, member admin refused, host admin
works, and a browser join that shows the right player in the panel.

## Build order

1. Slice 1 (done): company/faction state, direct + civ orders,
   admin gate + log, network era names, web command panel, docs.
2. Slice 2 (done): power/bandwidth/coverage/security systems, 6
   factions playable with strengths/weaknesses, relations (ally,
   trade pact, truce, rival, war, embargo) with trust, refound,
   scores, AI companies.
3. Slice 3 (done small): room link multiplayer on the existing
   server, as above.
4. Slice 4 (done small): GPS ground stations and space relay
   sites with real effects, as above. Balance, art pass and
   cleanup continue in later slices. The sky layer (satellite
   objects, orbit paths, fog of war) is not built yet.

## Powers per company kind and orders that bite (slice 5)

Each kind now has one act the other kinds cannot do. The act needs
the right kind. The sim refuses the act for other kinds.

- **White Hat Security:** `expose` hurts a target trust only.
  `patch` heals the most damaged site of another company by 0.5.
  A patch needs a damaged site. An ally or trade partner pays 12
  for a patch. Other targets pay 0. Patch waits 1200 ticks.
- **Regulator / Standards Body:** `audit` takes 25 from a target.
  A target needs at least one site. Audit waits 1200 ticks.
  The fee goes to the regulator treasury and spectrum fees.
- **Black Hat Collective:** `darknet` pays 25. It waits 1800 ticks.
  It costs the black hat trust. A white hat in the world makes
  black hat trust fall faster in the network tick.
- **Hardware Vendor:** `sell_kit` takes 20 from a target and pays
  the vendor 20. It works under Ally, Trade Pact, Truce, or Neutral.
  It does not work under Rival, War, or Embargo. A vendor ally or
  trade partner gives the buyer 1/5 off build cost, and the vendor
  gets 1/5 of cost plus one kit sale.

Standing orders now change the numbers in the network tick:

- `expand`: range times 5/4 (one quarter more reach).
- `defend`: attack chance per site falls to 1/1000 from 2/1000.
- `trade`: ISP income times 3/2. Vendor and others times 5/4.
- `research`: fault chance times 90/100. Score plus 8 per tick.
- `explore`: bandwidth times 11/10.
- `rest`: income halved.
- `harden`: fault chance halved, as before.

Community Mesh trust grows each network tick by 0.5 plus 0.1 per
town served. A white hat patch in the tick also heals real damage
by 0.5 on the repaired site.

AI companies rotate one faction act per network tick round:
white hat expose, black hat darknet, regulator audit, vendor
sell kit. The AI acts obey the same kind and cooldown rules.

Checks for slice 5: network tests 17 passed, 0 failed. The new
tests cover darknet pay and cooldown, kind refusal, sell kit,
audit site need and fee, patch heal and cooldown.

Still not built, told plain: sky satellites, orbit paths, line of
sight from orbit, and fog of war. Buildings are ground sites.
Coverage is flat range from a ground site. Delay is a modelled
number, not real per packet delay. Commands do not arrive late.

## Sky fleet and slow links (slice 6)

Each working space site now has a stand-in in the sky. One working
`satellite_uplink`, `orbital_relay`, or `deep_space_relay` site puts
one satellite in the sky list, owned by its company. The ground site
stays the real asset: it still costs power, still breaks, and still
pays income. The sky record adds three facts: height, reach, and a
ring angle that moves as ticks pass.

- `satellite_uplink`: height 800 km, reach 60 tiles, angle step 2
  per tick (fast low ring).
- `orbital_relay`: height 2000 km, reach 90 tiles, angle step 1
  per tick.
- `deep_space_relay`: height 35786 km, reach 140 tiles, angle step
  0 (fixed over the world, like a geostationary relay).

A slow space link now bites. When a company's modelled delay is
180 ms or more, its town income falls by one quarter in that tick.
A deep-space relay alone puts delay at 240 ms, so deep space trades
income for reach. Adding more ground sites does not raise delay
more: the numbers stack per kind, not per site.

Checks for slice 6: network tests cover a sky record appearing for
an uplink, its angle moving 600 ticks on, and a deep-space relay
sitting higher and wider than an uplink with delay over the cut.
The exactly-2-draws-per-site rule still holds: the sky derivation
and the delay cut use no RNG draws.

Still not built, told plain: satellites are stand-ins, not drawn on
the map. There is no line of sight from orbit, no signal shadow, no
fog of war, and no real per-packet delay. Commands do not arrive
late. Coverage from the ground site is unchanged by the sky list.

## Satellites drawn on the map (slice 7)

Each sky satellite now also carries the tile position of its ground
space site. The 2D map painter draws a small pixel satellite near
that site: a bright body with two blue wing panels. The offset from
the site comes from the ring angle. A low uplink moves fast around
its site. An orbital relay moves slower. A deep-space relay stays
fixed. The draw is visual only. No game rule reads the drawn
position, and coverage still comes from the ground site.

Checks for slice 7: the sim test for the uplink sky record now also
checks that the record carries a ground position. The web type
check must pass for the two new number fields.

Still not built, told plain: satellites are drawn only on the 2D
fallback map path. The main GPU map path does not draw them yet.
There is still no fog of war, no line of sight from orbit, and no
real per-packet delay. Commands do not arrive late.

## Satellites on the main map path (slice 8)

Satellites are now also drawn as small screen marks on the main map
path, not only on the 2D fallback path. Each mark follows the camera
like the fallen tribe marks. A mark is a bright body with two blue
wing panels. It sits near the ground site, shifted by the ring
angle. The mark title names the site kind, company, angle, height,
and reach. No game rule reads the mark position.

Checks for slice 8: a web unit test mounts the mark layer with one
satellite and with an empty sky list. The test checks the kind tag
and the title text. The type check must pass.

Still not built, told plain: the mark is a screen element, not a
game object in the GPU world. There is still no fog of war, no line
of sight from orbit, and no real per-packet delay. Commands do not
arrive late. The 2D fallback draw from slice 7 still works.

## Coverage rings and sight lines (slice 9)

Each satellite mark now also shows two helpers on the map. A ring
(a circle) is centred on the ground site. The ring diameter shows
the reach in tiles. A sight line (a straight line) joins the ground
site dot to the satellite mark. Both move with the camera, pan, and
zoom. No game rule reads them. Coverage still comes from the ground
site catalog range. This is a visual stand-in only.

Checks for slice 9: the web unit test now also checks one ring and
one sight line per satellite, with the kind tag. The type check
must pass.

Still not built, told plain: the ring is flat on the map. There is
no orbit path, no line of sight block by hills or storms, no jam
effect, and no fog of war (hidden map areas). Delay is still a
modelled number. Commands do not arrive late.

## Rain and storm block sky links (slice 10)

Rain or storm in the world now weakens sky links. In the town
reach rule, a satellite uplink, orbital relay, deep-space relay,
satellite dish, or telephone pole gets half reach in rain or
storm. Radio towers and ground lines keep full reach. Weather
is one world state. It is not per tile. No random draw is spent.

The coverage ring on the map still shows catalog reach. It does
not shrink in rain yet. Income still comes from towns served.
A deep-space relay in rain reaches 70 tiles, not 140. (Slice 11
supersedes the ring part: the ring now draws the reach right now.)

Checks for slice 10: network tests 20 passed. The new test
builds an uplink, counts towns in clear weather, then sets rain
and counts again. Rain towns must not exceed clear towns.

Still not built, told plain: no hill block, no per tile weather,
no jam act, and no fog of war yet. Delay is a modelled number.
Commands do not arrive late.

## Exact rain test and true ring (slice 11)

The slice 10 rain test was weak. Equal town counts passed it.
It now proves the rule at exact distances. One town sits 45 tiles
from an uplink. One sits 20 tiles away. Uplink reach is 60 tiles
in clear weather and 30 tiles in rain. Clear weather serves both
towns. Rain serves only the 20-tile town. A radio tower town at
20 tiles stays served in both weathers. No random draw changed.

Each sky record now carries its reach right now, called
effective_coverage. It equals catalog reach in clear weather.
It halves in rain or storm, by the same rule as town coverage.
Old saves with no such value still read as full reach until the
next network tick rebuilds the record. The web ring now draws
this value. The mark title shows the reach now, and the clear
reach too when they differ. The marker unit test now sets the
element size for one frame and checks the ring width matches
the cut reach.

Checks for slice 11: network tests 26 passed. The type check
passed. Web tests 14 passed. Both browser code builds passed.
The app bundle build passed. The headless browser run found the
satellite mark and its ring in the page, with no page errors.

Still not built, told plain: no hill block, no per tile weather,
no jam act, and no fog of war yet. Delay is a modelled number.
Commands do not arrive late.

## Fog of war (slice 12)

Fog of war means dark ground you cannot see. Each company now
has seen ground. It is the ground its working sites reach right
now, plus a small patch on each town it serves. Reach uses the
same rules as town coverage. Rain cuts sky reach in half.
The sim sends the circles to the web layer each frame. The web
layer draws dark squares on all ground outside your own circles.
It draws nothing when the list is empty. An old save with no
circles shows no fog until the next network tick fills them.

Other players keep the full map in this slice. The sim sends
all companies' circles in one list. The web layer picks only
your company's circles. A true per-player map needs a server
change. That is not built in this slice.

No game rule reads seen ground yet. Towns, income, and attacks
work as before. Sight by hills and moving scouts is not built.
Fog here means network reach only, not eyes on the ground.

Checks for slice 12: network tests 26 passed. The new asserts
in the rain test check one reach-60 circle and two town circles
in clear weather, then one reach-30 circle and one town circle
in rain. The type check passed. Web tests 17 passed, with 3 new
fog tests. Both browser code builds passed. The app bundle
build passed. The headless browser run found the fog canvas
with no page errors.

Still not built, told plain: no hill block, no per tile weather,
no jam act, no true per-player server fog, and no scout sight.
Delay is a modelled number. Commands do not arrive late.

## Remembered ground (slice 13)

Ground you once saw stays lightly dark after the site dies or
rain cuts its reach. Ground you never saw stays fully dark.
Ground in reach now is clear. The sim adds each tick's seen
circles to a remembered list. A circle is stored once per
company, centre, and radius. Old saves load with no remembered
list. The first tick fills it. No game rule reads this list.
It is a display layer only, like slice 12 fog. It is sent as a
plain list for now. A packed bit form is a later slice.

## Per-player lists from the server (slice 14)

In room mode the server filters sight lists per player. A member
client gets only circles for companies it owns. The host client
gets all circles. With rooms off the server sends frames as
before, with no filter. (Slice 16 corrects this paragraph: the
first version of the filter did not work on real frames, and a
client with no valid token used to get the full frame.) The web client sends its room token as
`?token=` on the socket URL. It sends the same token as a header
on the snapshot request. The rest of the frame is not filtered.
Any client can still read company stats, towns, and creatures
in the frame. This is an honest-client filter, not true fog.
Checks for slice 14: server transport tests 6 passed, with 2 new
filter tests. The type check passed. Web fog and sky mark tests
passed. The app bundle build passed. No browser code rebuild was
needed. No sim rule changed.

## Closed-panel map check (slice 15)

The headless browser run built a satellite uplink, closed the
panel, and took a map screenshot. The world was in clear weather.
No rain was seen. The shot shows the full world map at far zoom
with the intro hint box. The fog squares are too small to judge
at this zoom by eye. The rain ring shrink and the three shade
fog look still need a close zoom shot in world rain. Use the
close zoom in game and set world rain by play, then look again.
The automated checks prove the data path. The look itself is
not proved by this shot. Checks: fog canvas found, sky mark and
ring found, no page errors.

## Hardening and the merge bond (slice 16)

Review found real holes; this slice closes them.

- **The room sight filter works now.** It used to decode frames through
  a JSON value, which real frames cannot be (they carry byte arrays), so
  every member silently got the full frame. It decodes MessagePack
  directly now, and a test uses a frame with a binary field.
- **A room is a real gate.** With rooms on, a websocket or snapshot with
  no valid token gets nothing (401). The web opens the join panel from a
  friend link and reloads after joining, so the socket reconnects with
  the token. (This corrects the earlier claim that a no-token client got
  empty sight lists: it used to get the whole frame.)
- **Power and bandwidth bite.** A town is served only while the company
  has spare capacity. A site with no power serves no town, and allies or
  merged partners can only share what they can carry. Power plants and
  bandwidth are now part of the loop, not a score number.
- **No free money.** `sell_kit`, `audit` and the ally patch fee move only
  what the other side really has; `sell_kit` and `expose` have cooldowns.
  A company cannot build without the treasury to pay.
- **Named targets are checked.** A `hostile_act` with a `building_id`
  only hits a building that belongs to the named target company.
- **Merge bond.** The highest-trust relation. Both sides must agree. In a
  merged network each side may give orders and build for the other's
  company too, coverage and trade routes are shared, and neither side can
  attack the other (patch is the one allowed act). Breaking it costs 70
  trust.
- **Business collaboration.** `support_company` lets you back a partner:
  `fund` moves your credits into their treasury and `teach` lifts their
  tribe to the next discovery. It is refused only against a rival, at war,
  or under embargo. This is how a company that cannot build a thing itself
  pushes along the partner that can.
- **Undersea cables and continents.** `subsea_cable` is a landing that may
  stand on water (every other site needs dry land) with a 220-tile reach, so
  a company on one continent can serve towns on another. The world already
  has several landmasses; the cable is what connects them.
- **Defeat and refound.** Defeat means no living people *and* no site.
  Refounding costs 50 credits and carries the old sites to the new
  company.
- **Rooms are bounded and hashed properly.** Passwords use Argon2id, not
  one fast SHA-256. Rooms expire after 12 idle hours, the store is capped,
  a room holds at most 16 players, and a token dies with its room.
- **Pacing and open rooms are host config.** `THB_NETWORK_TICK_EVERY`
  (60..60000) tunes the network tick (default 1200: one network pass per 1200 ticks), rooms need a password by default
  (`THB_OPEN_ROOMS=1` allows open rooms), and the in-game speed control still scales the world
  live. See `apps/server/.env.example`.
- **Smaller fixes.** Fog cells honour a migrated world's grid origin.
  A relation can be declined by lineage as well as id. Room members no
  longer see the god dock or host-only panel controls. The three new
  building kinds have their own look instead of sharing a sprite, and the
  themed era names have their own translatable words.

- **Your network grows from itself.** A new site must be within the reach
  of one of your own sites, or within 32 tiles of your town or your people.
  Long-range sites are stepping stones: a radio tower reaches 26, a
  satellite uplink 60, an undersea cable 220. Placement is a plan now, not a
  map-wide scatter.
- **Site upgrades.** Every site can rise to level 3 (price = half its
  catalog cost per level): more bandwidth and reach for that one site, in
  coverage, fog and the sky. The panel lists your sites with their level and
  the next price.
- **The signal cults.** The religion layer now speaks the machine-cult
  language (signals, devotion, consoles, the One Model, daemonism); see
  `docs/LORE.md` for the direction and the future mechanic.
- **Network tiers.** Higher kinds need a bigger network first: radio tower,
  data centre and dish at 3 sites; GPS and uplink at 6; orbital relay at 9;
  deep-space relay and undersea cable at 12.
- **A shared town is split.** When several companies serve one town its
  residents are divided between them, so two networks cannot both bill the
  same people.
- **Shared power.** Allies, trade partners and merged networks cover each
  other's power shortfall from surplus, in company order. A small partner can
  run a site beside a big ally's plant.
- **Room chat and company names.** A capped shared chat log rides the frame
  (`chat`, 50 lines), and an owner can rename their company. Both are member
  commands in rooms, so the server stamps the speaker from the token.
- **Contracts give the company loop a goal.** Each company works one
  standing contract at a time (serve towns, run sites, connected people,
  credits earned, trust, an ally or merge, a satellite uplink). Meeting it
  pays credits and score, then the next one starts. The ladder is
  deterministic and cycles in `CONTRACTS`, and the panel shows progress.
- **The name is The Human Network Box.** The web title, header, share card,
  notification, manifest, splash text, desktop app name and every locale
  say the new name (short form NetworkBox).

How to play and host is in `docs/PLAYING.md`. Keeping upstream work without
hurting the fork is written down in `docs/UPSTREAM.md`.

## Entity fog from the server (slice 17)

The per-player filter now hides entities, not only the sight lists. For a
room member the server drops people, animals, towns, settlements, ruins,
farms, vehicles, carcasses, prayers, festivals and buildings that lie
outside that player's own sight circles (Euclidean, as the fog is drawn),
and it filters the hot organism delta too, remapping its sparse rows. A
player always keeps their own lineage, wherever it walks.

Terrain, the sky and world-wide records still reach every client: this is
entity fog, not a per-player map. When a player has no sight circles yet
(before their first network tick) the frame passes through, so a new
player is never blind. The cost is a decode, filter and re-encode of every
frame for every member.

Checked live with two tokens on one room: the host frame held 313 people,
57 towns, 495 animals and 1500 buildings; the member frame held 0 people,
0 towns, 0 animals and only their own 6 buildings. The browser joined by
password, reloaded and rendered the filtered world with no page errors.

## Terrain fog from the server (slice 18)

The per-player filter now redacts the map's own bytes, not only entities.
For a room member, the flat terrain layers (`tiles`, `biomes`, `depth_map`)
are zeroed in every cell outside the union of that player's `seen` and
`explored` circles, using the grid's origin so circle and cell share one
coordinate space. The grid keeps its width and height, so the client still
lays its fog over the whole map; it just has nothing to reveal under the
dark. Remembered ground stays because `explored` counts, not only current
sight. A layer of the wrong size is left alone rather than half-redacted,
and a player with no circles yet gets the frame unchanged (same rule as
entity fog).

Still shared, told plain: the `structure`, `roads`, fertility and hazard
layers, the lineage maps and other world-wide records. The host keeps the
full map. Checks: server transport tests 9 passed (one new test covers the
sight mask, the explored-only case and the grid size); the full server
suite is 50 passed.
