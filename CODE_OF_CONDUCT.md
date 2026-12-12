# Code of conduct

Dune is a small project, and this is a short document. It says what we
are trying to build besides a simulator, what we expect of each other,
and what happens when that fails.

## Where this comes from

Dune stands on work done in two places that got something right about
how people build software together: Berkeley, where SPICE was written
and given away, and the Computing Science Research Center at Bell Labs,
where Unix was. The second debt is direct: the schematics Dune reads
are written in pic, Brian Kernighan's picture language.

Dennis Ritchie, looking back at why Unix was started, wrote:

> What we wanted to preserve was not just a good environment in which
> to do programming, but a system around which a fellowship could form.
> We knew from experience that the essence of communal computing, as
> supplied by remote-access, time-shared machines, is not just to type
> programs into a terminal instead of a keypunch, but to encourage
> close communication.
>
> — Dennis M. Ritchie, "The Evolution of the Unix Time-sharing System"
> (1979)

Brian Kernighan's *UNIX: A History and a Memoir* (2019) is an account
of that fellowship from the inside. Its argument is that Unix cannot be
explained by its technical ideas alone: it also took a place where
people were trusted to choose their problems, worked in the open, used
each other's programs daily and said plainly what they thought of them.
We admire that, and it is the model for how this project is run.

The same group left a description of its style of work that we also try
to follow:

> Make each program do one thing well. To do a new job, build afresh
> rather than complicate old programs by adding new "features."
>
> Expect the output of every program to become the input to another, as
> yet unknown, program. […]
>
> Design and build software, even operating systems, to be tried early,
> ideally within weeks. Don't hesitate to throw away the clumsy parts
> and rebuild them.
>
> Use tools in preference to unskilled help to lighten a programming
> task, even if you have to detour to build the tools and expect to
> throw some of them out after you've finished using them.
>
> — M. D. McIlroy, E. N. Pinson and B. A. Tague, "UNIX Time-Sharing
> System: Foreword", *The Bell System Technical Journal* 57(6), 1978

## What we expect

- **Criticise the work, never the person.** A deck that Dune gets
  wrong, a measurement that contradicts a claim, a simpler way to do
  the same thing: these are the most useful things you can bring. Say
  them directly, and say them about the code.
- **Show the evidence.** The project settles disagreements by running
  the circuit. Bring the deck and the numbers; expect to be asked for
  them; do not take the question as distrust.
- **Assume good faith and competence.** The person on the other side
  may be new to SPICE, to Rust or to English. Answer the question that
  was asked. Nobody here is too junior to be right.
- **Be open.** Design is discussed in issues and pull requests, where
  the next person can read it. A decision that deviates from SPICE3f5
  is written down with its reason.
- **Give credit.** Dune is a translation of other people's code. Name
  the source of what you bring, and the people whose work you build on.
- **Keep it small.** Prefer the change that does one thing, and the
  explanation that fits in a paragraph.

## What we do not accept

- Insults, mockery or contempt, towards anyone, for any reason.
- Harassment or discrimination of any kind, including on the grounds of
  age, disability, ethnicity, gender identity or expression,
  nationality, race, religion, sexual orientation or level of
  experience.
- Sexual language or imagery, and unwelcome personal attention.
- Publishing someone's private information without their permission.
- Persisting after being asked to stop.

This applies in the repository (issues, pull requests, discussions,
commit messages, review comments) and wherever someone speaks for the
project.

## When something goes wrong

Write to the maintainer, André Leite, at <leite@castlab.org>. Your
report is confidential: it is not shared, and you are not named,
without your consent.

The maintainer will read it, reply to you, and act in proportion to
what happened: a private word, the removal of a comment, a temporary
block, or a permanent one. Someone who made an honest mistake and
corrects it is welcome to stay.

Dune has one maintainer at present. If your report is about him, use
GitHub's own channel instead: the "Report content" entry in the menu of
any comment, issue or pull request reaches GitHub's staff, not the
project.

## References

- Brian W. Kernighan. *UNIX: A History and a Memoir*. Kindle Direct
  Publishing, 2019. ISBN 978-1695978553.
- Dennis M. Ritchie. "The Evolution of the Unix Time-sharing System".
  *Language Design and Programming Methodology*, Sydney, 1979 (Lecture
  Notes in Computer Science 79); reprinted in the *AT&T Bell
  Laboratories Technical Journal*, October 1984.
  <https://www.nokia.com/bell-labs/about/dennis-m-ritchie/hist.html>
- M. D. McIlroy, E. N. Pinson and B. A. Tague. "UNIX Time-Sharing
  System: Foreword". *The Bell System Technical Journal* 57(6),
  1899–1904, 1978.
