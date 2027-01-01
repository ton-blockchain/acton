import {openDB} from "idb"

const DEVICE_UID_KEY = "actonscanFaucetDeviceUid"
const COOKIE_MAX_AGE = 365 * 24 * 60 * 60
const DB_TIMEOUT_MS = 500

let pageDeviceUid: Promise<string> | undefined

export function faucetDeviceUid(): Promise<string> {
  // All requests in this page must use the same UID, even without browser storage.
  pageDeviceUid ??= loadDeviceUid().catch(() => "default")
  return pageDeviceUid
}

async function loadDeviceUid(): Promise<string> {
  const tx = await openDeviceTransaction()
  // The first non-empty value wins.
  const stores = [
    {
      read: () => localStorage.getItem(DEVICE_UID_KEY),
      write: (value: string) => localStorage.setItem(DEVICE_UID_KEY, value),
    },
    {
      read: readCookie,
      write: writeCookie,
    },
    {
      read: () => tx?.store.get(DEVICE_UID_KEY),
      write: (value: string) => tx?.store.put(value, DEVICE_UID_KEY),
    },
    {
      read: () => sessionStorage.getItem(DEVICE_UID_KEY),
      write: (value: string) => sessionStorage.setItem(DEVICE_UID_KEY, value),
    },
  ]

  const reads = await Promise.allSettled(stores.map(async store => store.read()))
  const values = reads.map(result => (result.status === "fulfilled" ? result.value : undefined))
  const uid = values.find(Boolean) ?? generateDeviceUid()
  const writes = stores.map(async (store, index) => {
    if (values[index] !== uid) await store.write(uid)
  })
  await Promise.allSettled([...writes, tx?.done])
  return uid
}

async function openDeviceTransaction() {
  let timeout: ReturnType<typeof setTimeout> | undefined
  try {
    return await Promise.race([
      openDB("acton-faucet", 1, {
        upgrade(db) {
          db.createObjectStore("device")
        },
      }).then(db => {
        // A single transaction serializes first visits from concurrent tabs.
        const tx = db.transaction("device", "readwrite")
        db.close()
        return tx
      }),
      new Promise<undefined>(resolve => {
        timeout = setTimeout(() => resolve(undefined), DB_TIMEOUT_MS)
      }),
    ])
  } catch {
    return undefined
  } finally {
    clearTimeout(timeout)
  }
}

function readCookie(): string | undefined {
  const prefix = `${DEVICE_UID_KEY}=`
  const cookie = document.cookie
    .split(";")
    .map(entry => entry.trim())
    .find(entry => entry.startsWith(prefix))
  return cookie && decodeURIComponent(cookie.slice(prefix.length))
}

function writeCookie(uid: string): void {
  const secure = location.protocol === "https:" ? "; Secure" : ""
  // biome-ignore lint/suspicious/noDocumentCookie: Studio may run on HTTP without the Cookie Store API.
  document.cookie = `${DEVICE_UID_KEY}=${encodeURIComponent(uid)}; Path=/; Max-Age=${COOKIE_MAX_AGE}; SameSite=Lax${secure}`
}

function generateDeviceUid(): string {
  if (typeof crypto.randomUUID === "function") {
    return crypto.randomUUID()
  }

  const bytes = crypto.getRandomValues(new Uint8Array(16))
  return Array.from(bytes, byte => byte.toString(16).padStart(2, "0")).join("")
}
