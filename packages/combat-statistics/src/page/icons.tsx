import { type ReactNode, useReducer } from 'react'
import { type Role, roleOf } from '../jobs.js'
import { skillId } from '../view-model.js'

// The host serves the game's icons at fixed addresses. An address that failed to load is remembered for the life of
// the page, so a component that mounts with it, as a scrolling timeline does, draws the fallback in its first render
// instead of an empty frame; after RETRY_MS it is tried again, as the game data may have opened meanwhile.
const RETRY_MS = 60_000
const failures = new Map<string, number>()

/** The address to draw and what to do when it fails; null to draw the fallback */
function useImage(src: string | null) {
  const [, redraw] = useReducer((count: number) => count + 1, 0)
  if (src === null) return null
  const failed = failures.get(src)
  if (failed !== undefined && Date.now() - failed < RETRY_MS) return null
  return {
    src,
    onError: () => {
      failures.set(src, Date.now())
      redraw()
    },
  }
}

const ROLE_CLASS: Record<Role, string> = { tank: 'role-tank', healer: 'role-healer', dps: 'role-dps' }

/** The game's job icon; without it, the job abbreviation in the colors of its role. */
export function JobIcon({ job, abbreviation }: { job: number | null; abbreviation: string | undefined }) {
  const image = useImage(job === null ? null : `/client/icon/job/${job}`)
  if (image) return <img className="icon" src={image.src} alt={abbreviation ?? ''} onError={image.onError} />
  const role = roleOf(job)
  if (!role || !abbreviation) return <span className="icon" />
  return <span className={`icon job-tag ${ROLE_CLASS[role]}`}>{abbreviation}</span>
}

/** Stands for the limit break in the review, where a member has the icon of their job */
export const LimitBreakIcon = () => <span className="icon job-tag limit-break">LB</span>

/** The game's skill icon; without it the fallback, or an empty space so the names line up. */
export function SkillIcon({ skill, fallback }: { skill: string; fallback?: ReactNode }) {
  const id = skillId(skill)
  const image = useImage(id && `/client/icon/${id.kind}/${id.id}`)
  if (image) return <img className="icon" src={image.src} alt="" onError={image.onError} />
  return fallback ?? <span className="icon" />
}
