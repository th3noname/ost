# Trouter - Trouter Push Service

Microsoft's real-time push notification service for Teams. Delivers incoming call notifications, messages, and other events via WebSocket.

## Endpoint

```
wss://go.trouter.teams.microsoft.com
```

## Protocol

- WebSocket with Socket.IO framing
- Message types: `1::` (connect), `2::` (heartbeat), `3:::` (request and its reply), `5:::` (event), `6:::` (ack)
- `v4/c` (Teams' own client, OST's chat socket since TASK-0823): a check request
  (`GET <go>/?check=…&cor_id=…&epid=…&tc=…`, answered `Trouter`), then
  `wss://<go or the saved reconnectUrl>/v4/c?tc=…&timeout=40&epid=…&ccid=…&cor_id=…&con_num=…`,
  `user.authenticate` (the Skype token and the connection parameters saved from the last
  `trouter.connected`) after `1::`, then `trouter.connected` (`surl`, `ttl`, `ccid`,
  `reconnectUrl`, new connection parameters). With the kept endpoint id and those
  parameters, Trouter delivers what it stored while the client was away (`"mstore":true`).
- The older path (`/v4/a` negotiate, `/socket.io/1/`): a fallback, and the calling helpers'
  own short-lived sockets
- Requires IC3 token authentication

## Notification Paths

- `msg` - Messages
- `call` - Incoming calls
- `callinfo` - Call state updates

## Related Terms

- [IC3](ic3.md)
- [Socket.IO](socketio.md)
- [Registrar](registrar.md)
