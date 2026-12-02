//! Phase 4 scripted checks: the Images and PDF modules, run for real inside the core (the real sandbox, the real CSP,
//! the real pdf.js worker and WebAssembly). Only runs under OK_AUTOTEST=p4-files. Results are `UI PASS|FAIL | name | detail`
//! lines (the same format the other modes use).
//!
//! The module page is driven from inside: files are dropped on it with a synthetic drop event (the same code path as a real
//! drop), the buttons are clicked, and the two native dialogs (choose a folder, save as) are replaced by the test so nothing
//! waits for a person. The files the module writes are then looked at from here.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;
use tauri::AppHandle;

use crate::{
    autotest::{clear_key, eval_in, sleep, wait_for},
    host,
    state::{lock, Core},
    store,
};

fn check(core: &Core, name: &str, pass: bool, detail: impl AsRef<str>) {
    core.log(&format!("UI {} | {name} | {}", if pass { "PASS" } else { "FAIL" }, detail.as_ref()));
}

/// The helpers every driver script starts with.
const PRELUDE: &str = r#"
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const results=[];const check=(n,p,d)=>{results.push({n,p:!!p,d:String(d===undefined?'':d)});ok.storage.set('p4-partial',results.slice())};
window.addEventListener('unhandledrejection',e=>check('unhandled rejection',false,(e.reason&&(e.reason.stack||e.reason.message))||e.reason));window.addEventListener('error',e=>check('page error',false,e.message+' '+e.filename));
const RW=window.Worker;window.Worker=function(u,o){const w=new RW(u,o);w.addEventListener('error',e=>check('worker error',false,e.message+' '+e.filename+':'+e.lineno));w.addEventListener('messageerror',()=>check('worker messageerror',false,''));return w};
const until=async(fn,ms=20000)=>{const t=Date.now();while(Date.now()-t<ms){try{const v=await fn();if(v)return v}catch(e){}await sleep(80)}return null};
const root=()=>document.querySelector('.body > .body:not(.hide)')||document.querySelector('.body')||document.body;
const btn=(re,within)=>[...(within||document).querySelectorAll('button')].find(b=>re.test(b.textContent.trim())&&!b.disabled);
const png=async(w,h)=>{const c=new OffscreenCanvas(w,h);const x=c.getContext('2d');const g=x.createLinearGradient(0,0,w,0);g.addColorStop(0,'#c00');g.addColorStop(1,'#0cf');x.fillStyle=g;x.fillRect(0,0,w,h);x.fillStyle='#000';x.font='20px sans-serif';x.fillText('Hello',5,30);return new Uint8Array(await (await c.convertToBlob({type:'image/png'})).arrayBuffer())};
const drop=(files)=>{const dt=new DataTransfer();files.forEach(f=>dt.items.add(f));const t=document.querySelector('.page');t.dispatchEvent(new DragEvent('dragenter',{dataTransfer:dt,bubbles:true,cancelable:true}));t.dispatchEvent(new DragEvent('drop',{dataTransfer:dt,bubbles:true,cancelable:true}))};
function mkpdf(texts){const objs=[];const n=texts.length;const kids=texts.map((_,i)=>(4+i*2)+' 0 R').join(' ');
 objs[1]='<< /Type /Catalog /Pages 2 0 R >>';objs[2]='<< /Type /Pages /Kids ['+kids+'] /Count '+n+' >>';objs[3]='<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>';
 texts.forEach((t,i)=>{const s='BT /F1 24 Tf 72 700 Td ('+t+') Tj ET\nBT /F1 12 Tf 72 650 Td (Item) Tj 200 0 Td (Qty) Tj 100 0 Td (Price) Tj ET\nBT /F1 12 Tf 72 630 Td (Pen) Tj 200 0 Td (12) Tj 100 0 Td (3.50) Tj ET';
  objs[4+i*2]='<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents '+(5+i*2)+' 0 R /Resources << /Font << /F1 3 0 R >> >> >>';objs[5+i*2]='<< /Length '+s.length+' >>\nstream\n'+s+'\nendstream'});
 let out='%PDF-1.4\n';const off=[];for(let i=1;i<objs.length;i++){off[i]=out.length;out+=i+' 0 obj\n'+objs[i]+'\nendobj\n'}
 const x=out.length;out+='xref\n0 '+objs.length+'\n0000000000 65535 f \n'+off.slice(1).map(o=>String(o).padStart(10,'0')+' 00000 n \n').join('')+'trailer\n<< /Size '+objs.length+' /Root 1 0 R >>\nstartxref\n'+x+'\n%%EOF';
 return new TextEncoder().encode(out)}
let saves=0;const saved=[];
ok.files.pickFolder=async()=>({handle:'__HANDLE__',name:'p4out'});
ok.files.saveAs=async(o,d)=>{const name='saveas-'+(++saves)+'-'+o.defaultName;await ok.files.write(name,d);saved.push(name);return {saved:true,name:o.defaultName}};
const errs=()=>[...document.querySelectorAll('.err')].map(e=>e.textContent.trim()).filter(Boolean).join(' | ');
const tab=async(label)=>{const b=[...document.querySelectorAll('.tabs button')].find(x=>x.textContent.trim()===label);b&&b.click();await sleep(250)};
const finish=async(key)=>{await ok.storage.set(key,{results,saved})};
"#;

const IMAGES_JS: &str = r#"(async()=>{try{
__PRELUDE__

const p=await png(240,160);
// 1. convert: drop a picture on the page, press Convert
drop([new File([p],'p4pic.png',{type:'image/png'})]);
let row=await until(()=>root().querySelector('tbody tr'));
check('images: a dropped picture appears in the list',!!row,row?row.textContent.trim().slice(0,60):'no row');
let go=await until(()=>btn(/^Convert 1 picture/,root()));
check('images: the Convert button is ready',!!go,'');
go&&go.click();
let done=await until(()=>root().querySelector('.done-box'),30000);
check('images: Convert finishes',!!done,(done?done.textContent.trim():errs()||root().textContent.slice(0,200)));
// 2. a made-up HEIC: the HEIC decoder (WebAssembly) must start, and say it can't read this file, not fail to load
drop([new File([new Uint8Array(500).map((_,i)=>(i*37)&255)],'p4bogus.heic')]);
await until(()=>[...root().querySelectorAll('tbody tr')].length>=2);
go=await until(()=>btn(/^Convert 1 picture/,root()));
go&&go.click();
const bad=await until(()=>root().querySelector('.badge.danger'),30000);
check('images: HEIC decoder (WebAssembly in a worker) starts and refuses a broken file in plain words',!!bad&&/HEIC|picture/i.test(bad.title||bad.textContent),bad?(bad.title||bad.textContent).slice(0,120):'no error shown');
// 3. black & white
await sleep(300);
[...document.querySelectorAll('.head .chip')].find(c=>/Black/.test(c.textContent)).click();
await sleep(400);
drop([new File([p],'p4bw.png',{type:'image/png'})]);
const th=await until(()=>root().querySelector('.thumb img'),20000);
check('images: black & white thumbnail is drawn',!!th,'');
const cv=root().querySelectorAll('canvas');
let ink=false;if(cv[1]&&cv[1].width>0){const d=cv[1].getContext('2d').getImageData(0,0,cv[1].width,cv[1].height).data;let b=0,w=0,other=0;for(let i=0;i<d.length;i+=4){if(d[i]===0)b++;else if(d[i]===255)w++;else other++}ink=b>0&&w>0&&other===0}
check('images: the preview is pure black and white',ink,'');
go=await until(()=>btn(/^Make 1 picture/,root()));
go&&go.click();
done=await until(()=>root().querySelector('.done-box'),30000);
check('images: Black & white finishes',!!done,(done?done.textContent.trim():errs()));
await finish('p4-images');
}catch(e){await ok.storage.set('p4-images',{fatal:String(e&&e.stack||e)})}})()"#;

const PDF_JS: &str = r#"(async()=>{try{
__PRELUDE__
const A=mkpdf(['Alpha page one','Alpha page two']);const B=mkpdf(['Beta only']);
const fileA=()=>new File([A],'p4a.pdf',{type:'application/pdf'});const fileB=()=>new File([B],'p4b.pdf',{type:'application/pdf'});
const wait_saved=async(n)=>until(()=>saved.length>=n||document.querySelector('.err'),30000);
// merge (first tab)
drop([fileA(),fileB()]);
await until(()=>document.querySelectorAll('.mrow').length===2);
check('pdf merge: two dropped PDFs are listed with their page counts',document.querySelectorAll('.mrow').length===2&&/2 pages/.test(document.body.textContent),'');
let go=await until(()=>btn(/^Merge 2 PDFs \(3 pages\)/));
check('pdf merge: the button says 3 pages',!!go,'');
go&&go.click();await wait_saved(1);
check('pdf merge: saved',saved.length>=1&&!errs(),errs()||saved[0]);
// organise: thumbnails use pdf.js (worker, fonts, wasm) from the module's own folder
await tab('Organise pages');drop([fileA()]);
await until(()=>document.querySelectorAll('.pcell').length===2);
check('pdf organise: the page cells are listed (thumbnails load lazily and this test window is 2x2 pixels, so they are not checked here)',document.querySelectorAll('.pcell').length===2&&!errs(),errs());
document.querySelector('.pcell button[title="Rotate right"]').click();await sleep(200);
go=await until(()=>btn(/^Save 2 pages/));go&&go.click();await wait_saved(2);
check('pdf organise: saved after a rotation',saved.length>=2&&!errs(),errs()||saved[1]);
// split: one PDF per page, into the chosen folder
await tab('Split / extract');const merged=await ok.files.read(saved[0],{as:'bytes'});drop([new File([merged],'p4merged.pdf',{type:'application/pdf'})]);
const of3=await until(()=>/Pages \(of 3\)/.test(document.body.textContent)||document.querySelector('.err'));check('pdf merge: the merged file opens again and has 3 pages',!!of3&&!errs(),errs()||'3 pages');
drop([fileA()]);await until(()=>/Pages \(of 2\)/.test(document.body.textContent));
await until(()=>document.querySelector('input[type=radio][value=each]'));
document.querySelector('input[type=radio][value=each]').click();await sleep(300);
go=await until(()=>btn(/^Create 2 PDFs/));go&&go.click();
await until(()=>document.querySelector('.done-box')||document.querySelector('.err'),30000);
check('pdf split: two files saved in the folder',/Saved 2 files/.test(document.body.textContent)&&!errs(),errs()||(document.querySelector('.done-box')||{textContent:'no result'}).textContent.trim().slice(0,100));
// pictures to pdf
await tab('Pictures to PDF');drop([new File([await png(300,200)],'p4pic.png',{type:'image/png'})]);
await until(()=>document.querySelector('.irow'));
go=await until(()=>btn(/^Create PDF from 1 picture/));go&&go.click();await wait_saved(3);
check('pdf pictures: saved a PDF',saved.length>=3&&!errs(),errs()||saved[2]);
// pdf to pictures
await tab('PDF to pictures');drop([fileA()]);
go=await until(()=>btn(/^Save 2 pictures/));
check('pdf to pictures: the button counts 2 pictures',!!go,'');go&&go.click();
await until(()=>/Saved 2 files/.test(document.body.textContent)||document.querySelector('.err'),60000);
check('pdf to pictures: two pictures saved in the folder',/Saved 2 files/.test(document.body.textContent)&&!errs(),errs());
// excel
await tab('PDF to Excel');drop([fileA()]);
go=await until(()=>btn(/^Convert to Excel/));go&&go.click();await wait_saved(4);
check('pdf to excel: saved a workbook',saved.length>=4&&!errs(),errs()||saved[3]);
// reduce (a tiny PDF can't get smaller: it must say so, not fail)
await tab('Reduce size');drop([fileA()]);
go=await until(()=>btn(/^Make a smaller copy/));go&&go.click();
await until(()=>[...document.querySelectorAll('.warn-box')].some(x=>/isn't smaller|smaller/.test(x.textContent)&&!/Heads up/.test(x.textContent))||document.querySelector('.err')||saved.length>=5,60000);
check('pdf reduce: runs to the end (saved, or says it would not be smaller)',!errs()&&([...document.querySelectorAll('.warn-box')].some(x=>/smaller/.test(x.textContent)&&!/Heads up/.test(x.textContent))||saved.length>=5),errs());
await finish('p4-pdf');
}catch(e){await ok.storage.set('p4-pdf',{fatal:String(e&&e.stack||e)})}})()"#;

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn starts(path: &Path, magic: &[u8]) -> bool {
    fs::read(path).map(|b| b.starts_with(magic)).unwrap_or(false)
}

fn count(path: &Path, needle: &str) -> usize {
    let b = fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&b).matches(needle).count()
}

/// Open `module`, run `js` in it (with the folder handle filled in) and return what the script reported.
fn run_module(app: &AppHandle, core: &Core, module: &str, out: &Path, js: &str, key: &str) -> Option<Value> {
    let handle = format!("p4h-{module}");
    lock(&core.picks).insert(handle.clone(), (module.to_string(), PathBuf::from(out)));
    clear_key(core, module, key);
    let _ = host::open_page(app, module, None);
    let label = format!("mod-{module}");
    // wait until the page has said hello (its SDK is up)
    for _ in 0..100 {
        if crate::autotest::labels(app).contains(&label) {
            break;
        }
        sleep(100);
    }
    sleep(1800);
    let script = js.replace("__PRELUDE__", &PRELUDE.replace("__HANDLE__", &handle));
    eval_in(app, &label, &script);
    wait_for(core, module, key, 150_000)
}

fn report(core: &Core, module: &str, v: &Option<Value>) {
    match v {
        None => {
            let partial = crate::autotest::store_value(core, module, "p4-partial");
            check(core, &format!("{module}: the driver finished"), false, format!("no report within 150 s; got so far: {partial:?}"));
        }
        Some(v) => {
            if let Some(f) = v.get("fatal") {
                check(core, &format!("{module}: the driver ran"), false, f.to_string());
                return;
            }
            for r in v.get("results").and_then(|r| r.as_array()).cloned().unwrap_or_default() {
                check(core, r["n"].as_str().unwrap_or("?"), r["p"].as_bool().unwrap_or(false), r["d"].as_str().unwrap_or(""));
            }
        }
    }
}

pub fn files_scenario(app: &AppHandle, core: &Core) {
    let base = core.root.join("p4-out");
    let _ = fs::remove_dir_all(&base);

    // ---- Images
    let out = base.join("images");
    let _ = fs::create_dir_all(&out);
    let v = run_module(app, core, "images", &out, IMAGES_JS, "p4-images");
    report(core, "images", &v);
    let names = files(&out);
    core.log(&format!("P4 images folder: {names:?}"));
    check(core, "images: p4pic_converted.jpg is in the chosen folder and is a real JPEG", starts(&out.join("p4pic_converted.jpg"), &[0xff, 0xd8, 0xff]), format!("{names:?}"));
    check(core, "images: p4bw_bw.png is in the chosen folder and is a real PNG", starts(&out.join("p4bw_bw.png"), &[0x89, b'P', b'N', b'G']), format!("{names:?}"));
    check(core, "images: nothing was written for the broken HEIC", !names.iter().any(|n| n.contains("bogus")), format!("{names:?}"));
    // the module can't write a program or anything outside the folder through saveInto: the names are checked in Rust (unit tests); here, no stray files
    check(core, "images: only the two expected files were created", names.len() == 2, format!("{names:?}"));
    host::destroy_module(app, "images");

    // ---- PDF
    let out = base.join("pdf");
    let _ = fs::create_dir_all(&out);
    let v = run_module(app, core, "pdf", &out, PDF_JS, "p4-pdf");
    report(core, "pdf", &v);
    let names = files(&out);
    core.log(&format!("P4 pdf folder: {names:?}"));
    let own = store::files_dir(&core.root, "pdf");
    let saved: Vec<String> = v.as_ref().and_then(|v| v.get("saved")).and_then(|s| s.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    core.log(&format!("P4 pdf save-as files: {saved:?}"));
    if let Some(m) = saved.first() {
        let p = own.join(m);
        check(core, "pdf merge: the saved file is a PDF", starts(&p, b"%PDF"), format!("size {} bytes", fs::metadata(&p).map(|m| m.len()).unwrap_or(0)));
    }
    if let Some(m) = saved.get(1) {
        check(core, "pdf organise: the saved file is a PDF", starts(&own.join(m), b"%PDF"), m.clone());
    }
    check(core, "pdf split: p4a_page_1.pdf and p4a_page_2.pdf are real PDFs", starts(&out.join("p4a_page_1.pdf"), b"%PDF") && starts(&out.join("p4a_page_2.pdf"), b"%PDF"), format!("{names:?}"));
    if let Some(m) = saved.get(2) {
        check(core, "pdf pictures: the saved file is a PDF", starts(&own.join(m), b"%PDF"), m.clone());
    }
    check(core, "pdf to pictures: p4a_page_1.png and p4a_page_2.png are real PNGs", starts(&out.join("p4a_page_1.png"), &[0x89, b'P', b'N', b'G']) && starts(&out.join("p4a_page_2.png"), &[0x89, b'P', b'N', b'G']), format!("{names:?}"));
    if let Some(m) = saved.get(3) {
        let p = own.join(m);
        check(core, "pdf to excel: the workbook is a zip that holds the table text", starts(&p, b"PK") && count(&p, "Price") >= 1 && count(&p, "3.5") >= 1, format!("Price x{}, 3.5 x{}", count(&p, "Price"), count(&p, "3.5")));
    }
    host::destroy_module(app, "pdf");
    sleep(300);
    core.log("P4-DONE");
}

/// Open each module the way the sidebar does (the shell is told to navigate, so it sizes the page) and look at the real sizes.
pub fn layout_scenario(app: &AppHandle, core: &Core) {
    for module in ["images", "pdf", "contacts"] {
        clear_key(core, module, "p4-layout");
        let r = host::open_page(app, module, None);
        let _ = tauri::Emitter::emit_to(app, "main", "navigate", serde_json::json!({ "kind": "module", "id": module, "label": format!("mod-{module}") }));
        sleep(3500);
        eval_in(app, &format!("mod-{module}"), "(()=>{const r=e=>{const b=e?e.getBoundingClientRect():null;return b?[Math.round(b.x),Math.round(b.y),Math.round(b.width),Math.round(b.height)]:null};ok.storage.set('p4-layout',{win:[innerWidth,innerHeight],page:r(document.querySelector('.page')),app:r(document.getElementById('app')),text:document.body.innerText.slice(0,80),err:document.title})})()");
        let v = wait_for(core, module, "p4-layout", 4000);
        core.log(&format!("P4 layout {module}: open {r:?}; {v:?}"));
        let wins = v.as_ref().and_then(|v| v.get("win")).and_then(|w| w.as_array()).map(|a| (a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0))).unwrap_or((0.0, 0.0));
        let page_h = v.as_ref().and_then(|v| v.get("page")).and_then(|p| p.as_array()).map(|a| a[3].as_f64().unwrap_or(0.0)).unwrap_or(0.0);
        check(core, &format!("{module}: opened from the sidebar it has a real window size and a page that fills it"), wins.0 > 300.0 && wins.1 > 200.0 && page_h > 100.0, format!("window {wins:?}, page height {page_h}"));
        host::destroy_module(app, module);
    }
    core.log("P4-DONE");
}
