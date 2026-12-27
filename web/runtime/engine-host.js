// Real Wasm ABI, restore path and per-host catalogue cache. Storage and its
// transaction lock are owned by runtime/storage.js.
async function createClinicEngine() {
    const storage = createBrowserSaveSession();
    const encoder = new TextEncoder();
    const decoder = new TextDecoder();
    let engine, response;
    let restoreWarning;

    function read(ptr, length) {
        return decoder.decode(new Uint8Array(engine.memory.buffer, ptr, length));
    }

    function write(text) {
        const bytes = encoder.encode(text);
        const ptr = engine.input(bytes.length);
        // Rust may grow memory during allocation; get the buffer afterwards.
        new Uint8Array(engine.memory.buffer, ptr, bytes.length).set(bytes);
    }

    const { instance } = await WebAssembly.instantiate(await clinicWasmBytes(), {
        browser: {
            random_bytes(ptr, length) {
                const bytes = new Uint8Array(engine.memory.buffer, ptr, length);
                for (let i = 0; i < length; i += 65536) {
                    crypto.getRandomValues(bytes.subarray(i, i + 65536));
                }
            },
            persist(ptr, length) {
                return storage.persist(() => read(ptr, length));
            },
            reply(ptr, length) {
                response = JSON.parse(read(ptr, length));
            }
        }
    });
    engine = instance.exports;
    const saved = storage.readPrimary();
    if (saved !== null) {
        write(saved);
        const restored = engine.restore();
        if (!restored) {
            // Leave the original untouched on reload, including when storage is full.
            storage.preserveOriginal(saved, true);
            restoreWarning = '无法恢复进度，原存档已保留。' + response.error +
                '。如开始新游戏，会先备份原存档。';
        } else if (response.skipped !== null) {
            storage.preserveOriginal(saved);
            if (response.skipped > 0) {
                restoreWarning = `已跳过 ${response.skipped} 条无效的图鉴、变体或近期病例记录。下次保存时会备份原存档。`;
            }
        }
        response = null;
    }
    // Transfer the read-only case and medication libraries once per session,
    // not on each tap. Checks and patient options still change by department.
    let catalogs, currentDepartment;
    return async function dispatchAction(action) {
        if (!catalogs && action.kind !== 'view') await dispatchAction({kind:'view'});
        if ((action.kind === 'start' && !isDutyDepartmentOpen(action.department)) ||
            (action.kind === 'next' && !isDutyDepartmentOpen(action.department ?? currentDepartment)) ||
            (['next', 'retry'].includes(action.kind) && !isDutyDepartmentOpen(currentDepartment))) {
            throw new Error('该科室暂未开放值班。');
        }

        const run = async () => {
            write(JSON.stringify(action));
            storage.resetError();
            engine.action();
            const result = response;
            response = null;
            if (result.error) throw new Error(storage.error || result.error);
            if (result.department) currentDepartment = result.department;
            if (action.kind === 'view') {
                if (restoreWarning) {
                    result.restoreWarning = restoreWarning;
                    restoreWarning = null;
                }
                const {cases, departments, drugs, devices, surgeries, abbreviations} = result;
                catalogs = {cases, departments, drugs, devices, surgeries, abbreviations};
            } else if (action.kind !== 'settings') {
                Object.assign(result, catalogs);
            }
            return result;
        };
        return withBrowserSaveLock(action.kind, run);
    };
}
