// Index zero is the game’s adventurer row, which has no job icon.
export const jobs = [
  '',
  'GLA',
  'PGL',
  'MRD',
  'LNC',
  'ARC',
  'CNJ',
  'THM',
  'CRP',
  'BSM',
  'ARM',
  'GSM',
  'LTW',
  'WVR',
  'ALC',
  'CUL',
  'MIN',
  'BTN',
  'FSH',
  'PLD',
  'MNK',
  'WAR',
  'DRG',
  'BRD',
  'WHM',
  'BLM',
  'ACN',
  'SMN',
  'SCH',
  'ROG',
  'NIN',
  'MCH',
  'DRK',
  'AST',
  'SAM',
  'RDM',
  'BLU',
  'GNB',
  'DNC',
  'RPR',
  'SGE',
  'VPR',
  'PCT',
  'BST',
]
const aliases = new Map([
  ['GLD', 'GLA'],
  ['PUG', 'PGL'],
  ['BOT', 'BTN'],
  ['LWR', 'LTW'],
])
export function jobId(abbreviation) {
  const code = abbreviation.toUpperCase()
  return jobs.indexOf(aliases.get(code) ?? code)
}

/** The address at which the host serves the game's icon of a ClassJob row; null for a row without one */
export function jobIcon(id) {
  return id > 0 && jobs[id] ? `/client/icon/job/${id}` : null
}
