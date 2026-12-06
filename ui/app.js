'use strict';
const {invoke}=window.__TAURI__.core;
const {listen}=window.__TAURI__.event;
const $=id=>document.getElementById(id);
const popup=new URLSearchParams(location.search).get('view')==='popup';
document.documentElement.style.setProperty('--max-translation-height',Math.max(100,screen.availHeight*.52)+'px');
document.documentElement.style.setProperty('--max-nuance-height',Math.max(60,screen.availHeight*.22)+'px');
let config,recording=null,timer,recordTimer,setupBusy=false,translation='',currentDirection='',reverseBusy=false;
$(popup?'popup':'settings').hidden=false;
function resize(){requestAnimationFrame(()=>invoke('resize_content',{height:$(popup?'popup':'settings').getBoundingClientRect().height}).catch(console.error));}
function notice(text,ok=false){$('notice').hidden=!text;$('notice').textContent=String(text);$('notice').classList.toggle('success',ok);resize();}
function apply(c){if(!popup&&config&&config.engine!==c.engine)$('manual-key').value='';config=c;document.documentElement.dataset.theme=c.theme;
 if(!popup){$('theme').value=c.theme;$('autostart').checked=c.autostart;$('engine').value=c.engine;
 $('paused').textContent=c.paused?'Duraklatıldı':'';
 if(!recording){$('shortcut-selection').textContent=c.shortcut_selection.replaceAll('+',' + ');$('shortcut-ocr').textContent=c.shortcut_ocr.replaceAll('+',' + ');}
 const ai=['gemini','groq'].includes(c.engine);$('api-setup').hidden=!ai;$('local-setup').hidden=c.engine!=='local';
 $('key-status').textContent=ai&&c['has_'+c.engine+'_key']?'✓ Bağlandı · '+c[c.engine+'_key_hint']:'';
 $('local-status').textContent=c.local_model?c.local_model+' · '+c.local_url:'LM Studio veya Ollama sunucusunu başlatın.';
 if(c.startup_error)notice(c.startup_error);
 } resize();}
async function saveSettings(){try{apply(await invoke('update_settings',{theme:$('theme').value,autostart:$('autostart').checked,engine:$('engine').value}));notice('');}catch(e){apply(config);notice(e);}}
async function cancelRecording(){clearTimeout(recordTimer);const active=recording;recording=null;document.querySelectorAll('.recording').forEach(b=>b.classList.remove('recording'));if(active){try{await invoke('set_recording_shortcut',{recording:false});}catch(e){notice(e);}}if(config)apply(config);}
async function beginRecording(kind){await cancelRecording();try{await invoke('set_recording_shortcut',{recording:true});recording=kind;const b=$('shortcut-'+kind);b.textContent='Tuşlara basın...';b.classList.add('recording');recordTimer=setTimeout(cancelRecording,15000);}catch(e){notice(e);}}
function shortcut(e){let key=(e.key==='PrintScreen'||e.code==='PrintScreen')?'PrtSc':e.code==='Backquote'?'Backquote':e.key===' '?'Space':e.key;
 if(['Control','Alt','Shift','Meta','Unidentified'].includes(key))return null;
 if(!(/^([a-z0-9]|F([1-9]|1[0-2])|PrtSc|Space|Tab|Enter|Backquote)$/i.test(key)))return null;
 const parts=[];if(e.ctrlKey)parts.push('Ctrl');if(e.altKey)parts.push('Alt');if(e.shiftKey)parts.push('Shift');if(e.metaKey)parts.push('Win');if(!parts.length)return null;
 parts.push(key.length===1?key.toUpperCase():key);return parts.join('+');}
let committing=false;
async function captureShortcut(e){if(!recording||committing)return;e.preventDefault();e.stopPropagation();if(e.key==='Escape'){await cancelRecording();return;}const value=shortcut(e);if(!value)return;committing=true;
 const selection=recording==='selection'?value:config.shortcut_selection,ocr=recording==='ocr'?value:config.shortcut_ocr;
 try{await invoke('update_shortcuts',{selection,ocr});config=await invoke('get_config_view');notice('Kısayol kaydedildi.',true);}catch(err){notice(err);}finally{await cancelRecording();committing=false;}}
document.addEventListener('keydown',e=>{if(recording){captureShortcut(e);return;}if(popup&&e.key==='Tab'&&translation){e.preventDefault();if(!e.repeat)reverseTranslation();return;}if(e.key==='Escape')invoke('hide_window').catch(console.error);},true);
// Some Windows keyboards deliver PrintScreen only on keyup.
document.addEventListener('keyup',e=>{if(recording&&(e.key==='PrintScreen'||e.code==='PrintScreen'))captureShortcut(e);},true);
window.addEventListener('blur',()=>{if(recording)cancelRecording();if(!popup)$('manual-key').value='';});
async function testKey(manual){if(setupBusy)return;setupBusy=true;const provider=config.engine;const manualKey=manual?$('manual-key').value:null;$('manual-key').value='';$('paste-key').disabled=true;$('test-key').disabled=true;notice('Anahtar doğrulanıyor...');
 try{const result=await invoke('paste_and_test_api_key',{provider,manualKey});notice(result,true);}catch(e){notice(e);}finally{setupBusy=false;$('paste-key').disabled=false;$('test-key').disabled=false;}}
let popupRevision=0;
async function reverseTranslation(){
 if(!popup||!translation||!currentDirection||reverseBusy)return;
 reverseBusy=true;$('direction').disabled=true;
 try{await invoke('reverse_translate',{text:translation,currentDirection:currentDirection});}
 catch(e){$('engine-label').textContent=String(e);$('engine-label').hidden=false;resize();}
 finally{reverseBusy=false;$('direction').disabled=!translation;}
}
function renderPopup(state){
 if(!state||!['loading','translation','translation-error'].includes(state.event))return;
 if(!Number.isSafeInteger(state.revision)||state.revision<=popupRevision)return;
 popupRevision=state.revision;
 translation='';
 currentDirection='';
 $('copied').hidden=true;
 $('engine-label').hidden=true;
 $('engine-label').textContent='';
 $('source').textContent='';
 $('direction').textContent='';
 $('direction').disabled=true;
 $('direction').hidden=true;
 $('nuance').hidden=true;
 if(state.event==='translation'){
   const r=state.payload;
   translation=r.translation;
   $('source').textContent=r.source_text;
   currentDirection=r.direction;
   $('direction').textContent=r.direction+' ⇄';
   $('direction').disabled=reverseBusy;
   $('direction').hidden=false;
   $('translation').textContent=r.translation;
   $('nuance').textContent=r.nuance;
   $('nuance').hidden=!r.nuance;
 }else{
   $('translation').textContent=state.payload;
 }
 resize();
}
async function init(){
 await listen('config-changed',e=>apply(e.payload));
 if(popup){
 for(const event of ['loading','translation','translation-error']) {
   await listen(event,e=>renderPopup(e.payload));
 }
 renderPopup(await invoke('get_popup_state'));
 $('direction').onclick=reverseTranslation;
 $('translation').onclick=async()=>{if(!translation)return;try{await invoke('copy_translation',{text:translation});$('copied').hidden=false;clearTimeout(timer);timer=setTimeout(()=>$('copied').hidden=true,1500);}catch(e){$('engine-label').textContent=String(e);$('engine-label').hidden=false;resize();}};
 }else{
 await listen('notice',e=>notice(e.payload));await listen('recording-cancelled',()=>cancelRecording());
 $('close').onclick=()=>invoke('hide_window').catch(notice);
 for(const id of ['theme','autostart','engine'])$(id).onchange=saveSettings;
 for(const kind of ['selection','ocr'])$('shortcut-'+kind).onclick=()=>beginRecording(kind);
 $('get-key').onclick=()=>invoke('open_external_url',{kind:config.engine+'_key'}).catch(notice);
 $('paste-key').onclick=()=>testKey(false);$('test-key').onclick=()=>testKey(true);
 $('detect-local').onclick=async()=>{const b=$('detect-local');b.disabled=true;notice('Yerel sunucular aranıyor...');try{apply(await invoke('detect_local_ai'));notice('✓ Yerel model bağlandı.',true);}catch(e){notice(e);}finally{b.disabled=false;}};
 document.querySelector('details').ontoggle=()=>{if(!document.querySelector('details').open)$('manual-key').value='';resize();};
 }
 apply(await invoke('get_config_view'));
}
init().catch(e=>{if(popup)$('translation').textContent=String(e);else notice(e);});
