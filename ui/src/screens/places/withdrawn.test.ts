// WithdrawnList, places.restoreTask & PlaceScreen: closed details section, reasons (and null),
// put back, reload, failure toast, and empty-skills place.
import { render } from 'svelte/server'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { PlacesPort, SkillRow, WithdrawnTask } from '../../lib/bridge/places'
import { places } from '../../lib/data/places.svelte'
import { router } from '../../lib/router/router.svelte'
import { toast } from '../../lib/ui/toast.svelte'
import PlaceScreen from './PlaceScreen.svelte'
import WithdrawnList from './WithdrawnList.svelte'

const task = (task_id: string, patch: Partial<WithdrawnTask> = {}): WithdrawnTask => ({
  pack_id: 'atlas.ohm',
  task_id,
  title: `Task ${task_id}`,
  prompt: 'Line one\n  Line two  ',
  reason: 'unclear',
  withdrawn_utc: 100,
  ...patch,
})

const rowsOf = (html: string) => [...html.matchAll(/<li[^>]*data-testid="withdrawn-row"[^>]*>([\s\S]*?)<\/li>/g)].map((m) => m[1])

function mockPort(overrides: Partial<PlacesPort> = {}): PlacesPort {
  return {
    folderList: vi.fn().mockResolvedValue([]),
    skillList: vi.fn().mockResolvedValue([]),
    withdrawnList: vi.fn().mockResolvedValue([]),
    taskRestore: vi.fn().mockResolvedValue(undefined),
    ...overrides,
  } as unknown as PlacesPort
}

afterEach(() => {
  places.port = null
  places.skills = []
  places.withdrawn = []
  if (toast.status) toast.dismiss(toast.status.id)
  if (toast.alert) toast.dismiss(toast.alert.id)
  vi.restoreAllMocks()
})

describe('WithdrawnList', () => {
  it('renders a closed details section with count, shortened prompt, reasons and omits null reason', () => {
    const html = render(WithdrawnList, {
      props: {
        tasks: [
          task('a', { reason: 'answer' }),
          task('b', { reason: 'unclear' }),
          task('c', { reason: 'off_topic' }),
          task('d', { reason: null }),
        ],
      },
    }).body

    const detailsTag = html.match(/<details[^>]*data-testid="withdrawn"[^>]*>/)?.[0] ?? ''
    expect(detailsTag).not.toBe('')
    expect(detailsTag).not.toMatch(/\bopen\b/)
    expect(html).toContain('Taken out of the review · 4')

    const rows = rowsOf(html)
    expect(rows).toHaveLength(4)
    expect(rows[0]).toContain('Line one Line two')
    expect(rows[0]).toContain('Wrong answer')
    expect(rows[1]).toContain('Unclear')
    expect(rows[2]).toContain('Off topic')
    expect(rows[3]).not.toContain('data-testid="withdrawn-reason"')
    expect(rows[0]).toContain('data-testid="withdrawn-restore"')
    expect(rows[0]).toContain('Put back')
  })

  it('calls taskRestore, reloads skills and withdrawn list, and shows restoreFailed alert on failure', async () => {
    const remaining = [task('b', { reason: 'answer' })]
    const reloadedSkills: SkillRow[] = [{
      pack_id: 'atlas.ohm', task_id: 'a', title: 'Task a', thread_id: 't-ohm',
      subject: 'physics', folder_id: null, due_utc: 1, due: true, ready: true, firm: 1,
    }]
    const port = mockPort({
      skillList: vi.fn().mockResolvedValue(reloadedSkills),
      withdrawnList: vi.fn().mockResolvedValue(remaining),
    })
    places.port = port
    places.withdrawn = [task('a', { reason: 'unclear' }), ...remaining]

    expect(await places.restoreTask({ pack_id: 'atlas.ohm', task_id: 'a' })).toBe(true)
    expect(port.taskRestore).toHaveBeenCalledWith({ pack_id: 'atlas.ohm', task_id: 'a' })
    expect(port.skillList).toHaveBeenCalledTimes(1)
    expect(port.withdrawnList).toHaveBeenCalledTimes(1)
    expect(places.skills).toEqual(reloadedSkills)
    expect(places.withdrawn).toEqual(remaining)

    // Failure shows the restoreFailed alert toast.
    ;(port.taskRestore as ReturnType<typeof vi.fn>).mockRejectedValueOnce(new Error('boom'))
    expect(await places.restoreTask({ pack_id: 'atlas.ohm', task_id: 'b' })).toBe(false)
    expect(toast.alert?.text).toBe('The task could not be put back')
  })
})

describe('PlaceScreen with all skills withdrawn', () => {
  it('shows the withdrawn section with no error when a place has zero active skills, and hides it when none exist', () => {
    places.port = mockPort()
    places.status = 'ready'
    places.skills = []
    places.withdrawn = [task('a')]
    router.go('subject', 'physics')

    const withTasks = render(PlaceScreen).body
    expect(withTasks).toContain('data-testid="place-page"')
    expect(withTasks).not.toContain('data-testid="place-skill"')
    expect(withTasks).toContain('data-testid="withdrawn"')
    expect(toast.alert).toBeNull()

    places.withdrawn = []
    const empty = render(PlaceScreen).body
    expect(empty).not.toContain('data-testid="withdrawn"')
  })
})
