// The same visit for either allocator.
#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;
use renderer_page::Visit;
use renderer_solver::{Explorer, Waits};
use std::time::Instant;

pub fn run(name: &str) {
    let store = renderer_page::store();
    let page = r#"<!doctype html><style>.card{width:200px;display:inline-block;padding:4px;border:1px solid #ccc;border-radius:3px}.card b{color:#123}
        .row:nth-child(3n) .card{background:#eee}.on{color:red}.t{display:flex}.t>span{flex:1}@media (min-width:100px){.x{margin:2px}}</style><main id=m></main><script>
        const words='lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor'.split(' ');
        const h=(tag,props,...kids)=>{const e=document.createElement(tag);for(const [k,v] of Object.entries(props||{})){k==='style'?Object.assign(e.style,v):k in e&&k!=='className'?e[k]=v:e.setAttribute(k==='className'?'class':k,v)}e.append(...kids);return e};
        let state={items:Array.from({length:400},(_,i)=>({id:i,title:words[i%12]+' '+i,tags:[words[i%5],words[i%7]],price:(i*37%1000)/10}))};
        const card=(it)=>h('div',{className:'card x','data-id':it.id,style:{minHeight:20+it.id%9+'px'}},h('b',{},it.title),h('div',{className:'t'},...it.tags.map(t=>h('span',{title:t},t.replace(/o/g,'0')))),`$${it.price.toFixed(2)}`);
        function draw(){const m=document.getElementById('m');m.textContent='';for(let i=0;i<state.items.length;i+=4)m.append(h('div',{className:'row'},...state.items.slice(i,i+4).map(card)));return m.offsetHeight}
        const seen=new Map();let sum=0;
        for(let turn=0;turn<12;turn++){
          state=JSON.parse(JSON.stringify(state));state.items=state.items.map((it,i)=>({...it,price:it.price+turn,tags:[...it.tags].reverse()})).sort((a,b)=>a.title.localeCompare(b.title)||a.id-b.id);
          for(const it of state.items){const k=it.tags.join('-');seen.set(k,(seen.get(k)||0)+1)}
          sum+=draw();for(const e of document.querySelectorAll('.card:nth-child(2)'))e.classList.toggle('on');sum+=document.body.offsetHeight;
          for(const e of [...document.querySelectorAll('b')].slice(0,60)){e.style.paddingLeft=turn+'px';sum+=e.offsetWidth}
        }
        document.title=sum+' '+seen.size;
        </script>"#;
    let mut all = Vec::new();
    for _ in 0..7 {
        let begun = Instant::now();
        let mut explorer = Explorer::new(&store, page, &Visit::of(&[("location.href", "https://a.test/")]));
        explorer.measures_with(Box::new(ahem::Ahem::read()));
        let mut work = 0;
        while work < 40_000_000 && explorer.turn(1000) == Waits::New {
            work += explorer.spent();
        }
        all.push((begun.elapsed().as_millis(), work));
    }
    panic!("{name}: {all:?}");
}
