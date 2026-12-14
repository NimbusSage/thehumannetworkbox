// Peer-to-peer multiplayer: manual WebRTC signaling, a data channel, and the
// relay that carries room messages over it. See docs/MULTIPLAYER.md for how
// it fits with the hosted room and what is still to wire into the game loop.
export {
  createPeer,
  asBytes,
  iceComplete,
  type Peer,
  type PeerOptions,
  type PeerRole,
  type PeerState,
} from './peer'
export { decodeSignal, encodeSignal, type Signal, type SignalType } from './signaling'
export { peerWorker, type WorkerLike } from './peer-worker'
export {
  channelFromPeer,
  decodeMessage,
  encodeMessage,
  guestPeerRoom,
  hostPeerRoom,
  MsgKind,
  type Channel,
  type GuestRelay,
  type GuestSink,
  type HostRelay,
  type HostRelayOptions,
  type SimPort,
} from './bridge'
