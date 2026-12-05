/**
 * IndexedDB persistence for the Hissabeth PWA backend.
 * Stores local projects, active workspace snapshot, user preferences, and
 * user-imported AGF glass catalogs completely offline in the browser.
 */

const DB_NAME = 'hissabeth-pwa';
const DB_VERSION = 1;

export interface StoredProject {
    /** Virtual path key, e.g. `projects/doublet.hissabeth.json`. */
    path: string;
    json: string;
    updatedAt: number;
}

export interface StoredGlassCatalog {
    catalog: string;
    filename: string;
    text: string;
    glasses: number;
    installedAt: number;
}

const memoryKv = new Map<string, unknown>();
const memoryProjects = new Map<string, StoredProject>();
const memoryCatalogs = new Map<string, StoredGlassCatalog>();

let dbPromise: Promise<IDBDatabase | null> | null = null;

function openDb(): Promise<IDBDatabase | null> {
    if (typeof indexedDB === 'undefined') return Promise.resolve(null);
    dbPromise ??= new Promise<IDBDatabase | null>((resolve) => {
        try {
            const req = indexedDB.open(DB_NAME, DB_VERSION);
            req.addEventListener('upgradeneeded', () => {
                const db = req.result;
                if (!db.objectStoreNames.contains('kv')) db.createObjectStore('kv');
                if (!db.objectStoreNames.contains('projects')) {
                    db.createObjectStore('projects', { keyPath: 'path' });
                }
                if (!db.objectStoreNames.contains('glass_catalogs')) {
                    db.createObjectStore('glass_catalogs', { keyPath: 'catalog' });
                }
            });
            req.addEventListener('success', () => resolve(req.result));
            req.addEventListener('error', () => resolve(null));
        } catch {
            resolve(null);
        }
    });
    return dbPromise;
}

function idbRequest<T>(req: IDBRequest<T>): Promise<T> {
    return new Promise((resolve, reject) => {
        req.addEventListener('success', () => resolve(req.result));
        req.addEventListener('error', () =>
            reject(req.error ?? new Error('IndexedDB request failed')),
        );
    });
}

export async function kvGet<T>(key: string): Promise<T | undefined> {
    const db = await openDb();
    if (!db) return memoryKv.get(key) as T | undefined;
    const tx = db.transaction('kv', 'readonly');
    return idbRequest<T | undefined>(tx.objectStore('kv').get(key));
}

export async function kvSet<T>(key: string, value: T): Promise<void> {
    const db = await openDb();
    if (!db) {
        memoryKv.set(key, value);
        return;
    }
    const tx = db.transaction('kv', 'readwrite');
    await idbRequest(tx.objectStore('kv').put(value, key));
}

export async function listStoredProjects(): Promise<StoredProject[]> {
    const db = await openDb();
    if (!db)
        return Array.from(memoryProjects.values()).toSorted((a, b) => a.path.localeCompare(b.path));
    const tx = db.transaction('projects', 'readonly');
    const items = await idbRequest<StoredProject[]>(tx.objectStore('projects').getAll());
    return items.toSorted((a, b) => a.path.localeCompare(b.path));
}

export async function getStoredProject(path: string): Promise<StoredProject | undefined> {
    const db = await openDb();
    if (!db) return memoryProjects.get(path);
    const tx = db.transaction('projects', 'readonly');
    return idbRequest<StoredProject | undefined>(tx.objectStore('projects').get(path));
}

export async function saveStoredProject(project: StoredProject): Promise<void> {
    const db = await openDb();
    if (!db) {
        memoryProjects.set(project.path, project);
        return;
    }
    const tx = db.transaction('projects', 'readwrite');
    await idbRequest(tx.objectStore('projects').put(project));
}

export async function listStoredGlassCatalogs(): Promise<StoredGlassCatalog[]> {
    const db = await openDb();
    if (!db) return Array.from(memoryCatalogs.values());
    const tx = db.transaction('glass_catalogs', 'readonly');
    return idbRequest<StoredGlassCatalog[]>(tx.objectStore('glass_catalogs').getAll());
}

export async function putStoredGlassCatalog(entry: StoredGlassCatalog): Promise<void> {
    const db = await openDb();
    if (!db) {
        memoryCatalogs.set(entry.catalog, entry);
        return;
    }
    const tx = db.transaction('glass_catalogs', 'readwrite');
    await idbRequest(tx.objectStore('glass_catalogs').put(entry));
}

export async function deleteStoredGlassCatalog(catalog: string): Promise<void> {
    const db = await openDb();
    if (!db) {
        memoryCatalogs.delete(catalog);
        return;
    }
    const tx = db.transaction('glass_catalogs', 'readwrite');
    await idbRequest(tx.objectStore('glass_catalogs').delete(catalog));
}
