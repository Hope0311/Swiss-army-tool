// OfficeKit module SDK types (API 1). GENERATED from core/sdk/ok.ts by `npm run build:types`: don't edit by hand.
// Add to your tsconfig "include", or reference it:  /// <reference path="./ok.d.ts" />

type CoreError = {
    code: string;
    message: string;
};

type Handler = (payload: any) => void;

type Bytes = Uint8Array;

type FileFilter = {
    name: string;
    extensions: string[];
};

declare const ok: {
    api: number;
    /** Resolves once the core has said hello (events can flow). */
    hello: () => Promise<any>;
    /** Tell the core the module has drawn (used for timing and the watchdog). */
    ready: () => Promise<any>;
    /** Round trip to the core; resolves with the core's clock in ms. */
    ping: () => Promise<number>;
    on(name: string, fn: Handler): () => void;
    off(name: string, fn: Handler): void;
    storage: {
        get: <T = any>(key: string) => Promise<T | null>;
        set: (key: string, value: unknown) => Promise<void>;
        delete: (key: string) => Promise<void>;
        keys: () => Promise<string[]>;
    };
    files: {
        read: {
            (path: string, opts?: {
                as?: "text";
            }): Promise<string>;
            (path: string, opts: {
                as: "bytes";
            }): Promise<Bytes>;
        };
        write: (path: string, data: string | Bytes | ArrayBuffer) => Promise<void>;
        /** `modified` is milliseconds since 1970 (what `Date` takes). */
        list: (path?: string) => Promise<{
            name: string;
            isDir: boolean;
            size: number;
            modified: number;
        }[]>;
        delete: (path: string) => Promise<void>;
        /** Move or rename inside the module's own folder. It never replaces an existing file. */
        move: (from: string, to: string) => Promise<void>;
        pick: (opts?: {
            multiple?: boolean;
            filters?: FileFilter[];
        }) => Promise<{
            handle: string;
            name: string;
            size: number;
        }[]>;
        readPicked: {
            (handle: string, opts?: {
                as?: "bytes";
            }): Promise<Bytes>;
            (handle: string, opts: {
                as: "text";
            }): Promise<string>;
        };
        saveAs: (opts: {
            defaultName?: string;
            filters?: FileFilter[];
        }, data: string | Bytes | ArrayBuffer) => Promise<{
            saved: boolean;
            name?: string;
        }>;
    };
    settings: {
        get: <T = any>(key: string) => Promise<T>;
    };
    clipboard: {
        writeText: (text: string) => Promise<void>;
        readText: () => Promise<string>;
    };
    search: {
        publish: (items: {
            id: string;
            title: string;
            subtitle?: string;
            keywords?: string[];
        }[]) => Promise<number>;
    };
    notify: (title: string, body?: string) => Promise<void>;
    /** Send an event to this module's OTHER open pages and pop-ups (never to other modules). Receive it with `ok.on(name, ...)`. */
    broadcast: (name: string, data?: unknown) => Promise<void>;
    /** A typed command that ran in a hidden page is finished. OfficeKit closes the page (it does so after 10 seconds anyway). */
    done: () => Promise<void>;
    ui: {
        toast: (text: string) => Promise<void>;
        close: () => Promise<void>;
    };
};

interface Window { readonly ok: typeof ok }
