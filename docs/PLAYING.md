# Playing The Human Network Box

## Solo

Open the web app or the desktop app. The world starts playing on its own:
people are born, build, trade, fight and die whether or not you touch them.

You play a **company** (an organisation bound to one community):

1. Open the **Network** panel from the header (or the Network button).
2. Pick an organisation kind and a name, then **Found company**. It binds
   the community nearest the spot (or founds a family there).
3. **Build** sites near your network. The x/y fields default to your home
   town; leave them empty for that, or type coordinates. **Pick on map**
   lets you click a spot instead (undersea cable landings must be on water).
4. Give orders: **Expand / Defend / Trade / Research / Harden / Scout /
   Hold** for the whole company, or **Move / Scout / Guard / Hold** for the
   people near a point.
5. Watch power and bandwidth. A site with no power serves nothing, so build
   power plants or substations early. Contracts in the panel pay credits and
   score; upgrade your sites and your infrastructure when you can.

The world's own people keep asking for help - click a bubble over a town to
answer. The **Field guide** in the Network panel explains every organisation,
bond, building and rule.

If you get lost, the header has **stats**, **civ**, **search**,
**chronicles** and **settings**; settings has photo mode, save/export, a
fresh world and the tutorial again.

## With friends

One player hosts. Everyone plays in the same world, each with their own
company.

On the host machine:

```bash
THB_ROOMS=1 THB_SANDBOX=1 BIND_HOST=0.0.0.0 PORT=8000 simulation-rs
```

- `BIND_HOST` must be an address your friends can reach: your LAN address,
  or an overlay address (Tailscale, ZeroTier, WireGuard). Loopback is only
  your own machine. There is no relay yet.
- Rooms need a password by default. `THB_OPEN_ROOMS=1` allows open rooms on
  a trusted network.

Then open the Network panel and **Make room link**, or join a friend's link.
The link looks like `?room=ABC123&host=host:port`. Each player gets a private
token; the server decides who you are, so nobody can act as you. The host
keeps the god tools; members run their own company. Room chat is in the
panel.

From the desktop app the link is just the room query - friends append it to
the web app address they use.

## Pacing and settings

- `TICK_MS` (default 100) is the world tick in milliseconds; the in-game
  speed control scales it live.
- `THB_NETWORK_TICK_EVERY` (default 1200) is how many ticks pass between
  network passes: income, faults, fog and contracts. Larger is slower.
- `THB_OPEN_ROOMS`, `THB_ROOMS`, `THB_SANDBOX`, `BIND_HOST`, `PORT` are in
  `apps/server/.env.example`.

## The shape of a game

There is no hard win. A company grows by serving towns, completing
contracts, making partners, and climbing the network ladder from signal
fires to the quantum mesh. A strong alliance - or a **merge** - can be the
win you choose. Scores are optional and local.
