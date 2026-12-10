/// <reference types="vitest/jsdom" />
import '@testing-library/jest-dom'
import { vi } from 'vitest'

// Use the jsdom origin's storage even on Node versions with native Web Storage.
vi.stubGlobal('localStorage', jsdom.window.localStorage)
vi.stubGlobal('sessionStorage', jsdom.window.sessionStorage)
