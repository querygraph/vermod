#let ink = rgb("#152d3d")
#let sea = rgb("#006766")
#let umber = rgb("#96411c")
#let sans = "Avenir Next"
#let divider() = line(length:100%, stroke:.6pt+rgb("#bacdd1"))
#set document(title: "Verified Modules in Lean, OCaml, and Rust", description: "A TypeSec example, with questions from Dudley")
#set page(paper: "us-letter", margin: (x: 63pt, top: 66pt, bottom: 60pt),
  header: [
    #set text(font:sans,size:9pt,weight:"bold",fill:sea,tracking:1.2pt)
    VERMOD #h(1fr) #text(fill:ink)[LEAN  /  OCAML  /  RUST]
    #v(-3pt)
    #divider()
  ],
  footer: [
    #set text(font:sans, size:9pt, fill:ink)
    #divider()
    #v(-3pt)
    #link("https://github.com/querygraph/vermod/blob/main/INTRODUCTION.md")[github.com/querygraph/vermod] #h(1fr) #context counter(page).display("1")
  ])
#set text(font:("STIX Two Text","STIX Two Math"), size:12pt, fill:ink, lang:"en")
#set par(leading:.59em, spacing:1.08em)
#set enum(spacing:9pt,indent:3pt)
#set list(spacing:9pt,indent:2pt)
#show link: set text(fill:sea)
#show heading: set text(font:sans,fill:ink,weight:"bold")
#show heading.where(level:1): set text(size:21pt)
#show heading.where(level:2): set text(size:15pt,fill:sea)
#show heading.where(level:3): set text(size:15pt,fill:sea)
#show raw: set text(font:("Menlo","STIX Two Math"),size:9.8pt,fill:sea)
#show raw.where(block:true): it => block(width:100%,inset:9pt, fill:rgb("#f1f5f6"),radius:3pt,breakable:false)[#set par(leading:.53em);#set text(size:9.3pt,fill:ink);#it]
#show quote.where(block:true): it => block(width:100%,inset:(x:14pt,y:10pt),fill:rgb("#fff5e9"),stroke:(left:2.3pt+umber), breakable:false)[#show strong: set text(fill:umber,font:sans,size:10.5pt);#set par(spacing:7pt);#it.body]
#set table(inset:7pt,stroke:none,fill:(x,y)=>if y==0 {sea} else if calc.odd(y){rgb("#eff6f5")} else {rgb("#f6f9f8")})
#show table: set text(font:sans,size:10.4pt)
#show table.cell.where(y:0): set text(fill:white,weight:"bold")
#show heading.where(level:1): it => {
  if it.body != [Write the first proof] { pagebreak(weak:true) }
  it
}
#show heading.where(level:2): it => {
  if ([Compute both sides], [A faster join], [OCaml], [Break the program]).contains(it.body) {
    pagebreak(weak:true)
  }
  it
}
#align(left)[
  #v(55pt)
  #text(font:sans,weight:"bold",size:36pt)[$title$] \
  #text(font:sans,weight:"medium",size:24pt,fill:sea)[$subtitle$]
  #v(18pt)
  #link("https://chiefscientist.org/")[#text(font:sans,size:17pt)[$for(author)$$author$$endfor$]]
  #v(1fr)
  #divider()
  #v(12pt)
  #text(font:sans,weight:"bold",fill:sea)[$firstpair-publisher$] \
  // Pandoc escapes the second slash in a URL passed as Typst markup.
  #link("$firstpair-publisher-url$".replace("\\/", "/"))[firstpair.press]
  #v(12pt)
  Version $firstpair-version$ \
  Source commit #text(font:"Menlo",size:9pt)[$firstpair-commit$]
  #v(33pt)
]
#pagebreak()
#outline(depth:2,indent:1em)
$body$
