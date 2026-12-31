// Copyright (c) FFCafe. Licensed under AGPL-3.0-only.

declare const __MATCHA_UNIVERSALIS_API_KEY__: string | undefined

export const universalisApiKey =
  typeof __MATCHA_UNIVERSALIS_API_KEY__ === 'undefined' ? '' : __MATCHA_UNIVERSALIS_API_KEY__
