// Run with Node.js, Playwright and Chrome from the workspace root.
const {chromium} = require('playwright');
const fs = require('node:fs'), assert = require('node:assert/strict');
const read = file => fs.readFileSync(file, 'utf8');
const png = file => fs.readFileSync('assets/'+file+'.png', 'base64');
const html = read('ui/index.html')
  .replace('/*STYLE*/', () => read('ui/app.css'))
  .replace('<!--FOLDER-->', () => read('assets/folder.svg'))
  .replace('/*SCRIPT*/', () => read('ui/app.js'))
  .replace('DIR_PNG', png('directory')).replace('LOGO_PNG',png('app'))
  .replace('APP_VERSION',read('Cargo.toml').match(/version = "([^"]+)"/)[1]);
(async () => {
 const browser=await chromium.launch({channel:'chrome'});
 try {
 const p=await browser.newPage({viewport:{width:1000,height:714}});
 p.setDefaultTimeout(3000);
 const errors=[];
 p.on('pageerror',e=>errors.push(e.message));
 await p.setContent(html);
 assert.deepEqual(errors,[]);
 await p.evaluate(()=>{
   window.commands=[];
   window.ipc={postMessage:m=>commands.push(JSON.parse(m))};
   window.receive({type:'init',mode:'',args:[],engine:true,prefs:{theme:'dark',glass:false},recent:[],dark:true});
   window.loadTest=(n=0)=>{
     const path='素材集.zip';
     openArchive(path);
     const names=['01 设计/子目录/图.txt','02 资料/测试.txt','03 图像/示例.txt','说明.txt','合同.docx','清单.csv'];
     for (let i=0;i<n;i++) names.push('项目'+i+'.txt');
     window.receive({type:'list',entries:names.map(path=>({path,size:1234,method:'ZSTD',modified:'2026/12/22'})),bytes:24680,path});
   };
 });
 const shot=async name=>{if(process.env.SHOTS)await p.waitForTimeout(200);if(process.env.SHOTS)await p.screenshot({path:process.env.SHOTS+'/'+name+'.png'})};
 await shot('home');
 await p.evaluate(()=>loadTest());
 const rows=p.locator('#rows'), items=p.locator('#rows .item');
 const count=()=>p.evaluate(()=>selected.size);
 const drag=async (x,y,a,b,hold=0)=>{
   await p.mouse.move(x,y);await p.mouse.down();await p.mouse.move(a,b,{steps:8});
   await p.waitForTimeout(hold||40);
   assert.equal(await p.locator('#marquee').isVisible(),true);
   await p.mouse.up();
   assert.equal(await p.locator('#marquee').isVisible(),false);
 };
 assert.equal(await p.locator('#browser input[type=checkbox]').count(),0);
 let r=await rows.boundingBox();
 await drag(r.x+3,r.y+8,r.x+250,r.y+111);
 assert.equal(await count(),3);
 await items.nth(1).click({modifiers:['Control']});
 assert.equal(await count(),2);
 await p.keyboard.press('Control+a');
 assert.equal(await count(),6);
 await p.locator('#viewGrid').click();
 await p.waitForFunction(()=>document.querySelector('.tiles img')?.naturalWidth>0);
 await shot('grid');
 r=await rows.boundingBox();
 const c=await items.nth(1).boundingBox();
 await drag(r.x+3,r.y+7,c.x+c.width/2,c.y+100);
 assert.equal(await count(),2);
 const image=p.locator('.tiles img').first();
 const pos=await image.boundingBox();
 await p.mouse.move(pos.x+50,pos.y+50);await p.mouse.down();
 await p.mouse.move(pos.x+75,pos.y+25);await p.mouse.up();
 assert.deepEqual(await p.evaluate(()=>commands.findLast(x=>x.op==='dragOut')?.items),['01 设计','02 资料']);
 await p.evaluate(()=>receive({type:'dragDone',copied:false}));
 await image.dblclick();
 assert.equal(await p.evaluate(()=>folder),'01 设计');
 await image.dblclick();
 assert.equal(await p.evaluate(()=>folder),'01 设计/子目录');
 await p.keyboard.press('Alt+ArrowLeft');
 assert.equal(await p.evaluate(()=>folder),'01 设计');
 await p.keyboard.press('Alt+ArrowRight');
 assert.equal(await p.evaluate(()=>folder),'01 设计/子目录');
 await p.keyboard.press('Alt+ArrowLeft');
 await p.locator('#up').click();
 assert.equal(await p.locator('#forward').isDisabled(),true);
 await p.locator('#query').fill('资料');

 await p.locator('#query').fill('');
 await p.evaluate(()=>loadTest(230));
 assert.equal(await p.locator('#navBack').isDisabled(),true);
 await drag(r.x+2,r.y+10,r.x+r.width-35,r.y+r.height-1,460);
 assert.ok(await p.evaluate(()=>viewport.scrollTop>0 && selected.size>20));
 await p.locator('#viewList').click();
 await p.evaluate(()=>loadTest());
 await items.nth(3).click();
 await items.nth(5).click({modifiers:['Shift']});
 assert.equal(await count(),3);
 await p.keyboard.press('Space');
 assert.equal(await p.evaluate(()=>busy?.op),'preview');
 await p.evaluate(()=>receive({type:'preview',content:'test',item:current,encoding:'UTF-8'}));
 await p.keyboard.press('Alt+ArrowLeft');
 assert.equal(await p.evaluate(()=>modal),'preview');
 await p.keyboard.press('Space');
 await p.locator('#settings').click();
 await shot('settings');
 assert.equal(await p.locator('#startup').count(),0);
 assert.equal(await p.getByText(/开机|托盘/).count(),0);
 await p.evaluate(()=>receive({type:'integration',shell:true}));
 assert.equal(await p.locator('#shell').isChecked(),true);
 await p.locator('#shell').click();
 assert.deepEqual(await p.evaluate(()=>commands.findLast(x=>x.op==='shell')),{op:'shell',enabled:false});
 await p.evaluate(()=>receive({type:'integration',shell:false}));
 assert.equal(await p.locator('#shell').isChecked(),false);
 await p.locator('#theme').selectOption('light');
 await p.keyboard.press('Escape');
 await shot('light');
 assert.deepEqual(errors,[]);
 console.log('PASS list, grid, marquee, modifiers, auto-scroll, drag out, navigation, preview, themes');
 } finally {await browser.close()}
})().catch(e=>{console.error(e); process.exitCode=1});
