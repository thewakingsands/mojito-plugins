import { defineConfig } from 'vitest/config'
import { BaseSequencer, type TestSpecification } from 'vitest/node'

// Start the long recording tests early without changing the order of the other files.
function priority({ moduleId }: TestSpecification) {
  if (/\/combat-statistics\/src\/(entry|log\/(capacity|acceptance))\.test\.ts$/.test(moduleId)) return 0
  return moduleId.endsWith('/combat-statistics/src/log/store.test.ts') ? 1 : 2
}

class LogSequencer extends BaseSequencer {
  override async sort(files: TestSpecification[]) {
    const sorted = await super.sort(files)
    return sorted.sort((a, b) => priority(a) - priority(b))
  }
}

export default defineConfig({
  test: { include: ['packages/*/src/**/*.test.{ts,tsx}'], sequence: { sequencer: LogSequencer } },
})
