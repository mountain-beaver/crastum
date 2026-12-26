import { data } from './app.svelte'

/**
 * The pack revision to begin a session with. A session that exists keeps the revision it was
 * begun with: after a pack update, asking for the newer one is refused as another session.
 */
export async function sessionRev(session_id: string, latest: number): Promise<number> {
  const old = await data.call((p) => p.sessionOpen({ session_id }), { quiet: true })
  return old?.view.pack.rev ?? latest
}
