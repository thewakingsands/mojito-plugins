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

// The glowing textures are numbered by icon set, independently of the ClassJob sheet.
const glowIcons = {
  GLA: 62301,
  PGL: 62302,
  MRD: 62303,
  LNC: 62304,
  ARC: 62305,
  CNJ: 62306,
  THM: 62307,
  ACN: 62308,
  ROG: 62309,
  PLD: 62401,
  MNK: 62402,
  WAR: 62403,
  DRG: 62404,
  BRD: 62405,
  WHM: 62406,
  BLM: 62407,
  SMN: 62408,
  SCH: 62409,
  NIN: 62410,
  MCH: 62411,
  DRK: 62412,
  AST: 62413,
  SAM: 62414,
  RDM: 62415,
  BLU: 62416,
  GNB: 62417,
  DNC: 62418,
  RPR: 62419,
  SGE: 62420,
  VPR: 62421,
  PCT: 62422,
  BST: 62423,
  CRP: 62502,
  BSM: 62503,
  ARM: 62504,
  GSM: 62505,
  LTW: 62506,
  WVR: 62507,
  ALC: 62508,
  CUL: 62509,
  MIN: 62510,
  BTN: 62511,
  FSH: 62512,
}

export function glowJobIcon(id) {
  const icon = glowIcons[jobs[id]]
  return icon ? `/client/icon/${icon}` : null
}
