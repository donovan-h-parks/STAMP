Input files
===========

STAMP reads two files: a **profile**, which says how many sequences of each
feature each sample contains, and optionally a **metadata** file, which
says what is known about each sample and so defines groups of samples.

Every file STAMP reads can be **gzip-compressed** (``profile.spf.gz``,
``metadata.tsv.gz``, ``H01.k2report.gz``): profiles, metadata, the outputs
of profilers and the other formats below, in the window and on the
command line, and in directories of profiles. STAMP tells a
compressed file by its contents rather than its name, and leaves ``.gz`` out
of the sample names it takes from file names.

Profiles
--------

A STAMP profile (``.spf``) is a tab-separated text file, as written by a
spreadsheet's "Save as tab-delimited text". The first row holds headings.
The first columns give the hierarchy of each feature, from the most general
level to the most specific; the remaining columns hold one sample each.

.. code-block:: text

   Phylum          Genus           Sample1  Sample2  Sample3
   Firmicutes      Clostridium     120      98       15
   Firmicutes      Ruminococcus    45       60       3
   Bacteroidetes   Bacteroides     310      402      880
   Bacteroidetes   unclassified    12       8        30

* A **feature** is one row at the level being analysed: a genus, a gene
  family, a pathway. Analysing the profile above at the *Phylum* level adds
  up the rows of each phylum.
* The values are usually **counts of sequences** (reads, or genes). STAMP
  turns them into proportions itself. Some analyses need whole-number
  counts: :ref:`rarefaction curves against sequences <plot-rarefaction>`,
  the Chao1 richness estimate, and rarefying to the smallest sample.
  Profiles of proportions or normalised values can be analysed with every
  other test and diversity measure (Observed, Shannon and Simpson work on
  proportions, and the count-based tests of two samples round fractional
  values to whole numbers), but not with those. A value must be a number of
  zero or more: a negative number, ``nan`` or ``inf`` is reported as an
  error with its line.
* The hierarchy must be strict: each name must have one parent. A genus
  listed under two different families is reported as an error.
* Each level is chosen by its heading, so two levels cannot share one, and
  none can be called *Entire sample*, STAMP's name for the whole sample.
* Names containing **unclassified** stand for sequences that could not be
  assigned at that level. How they are treated is a choice (below). A cell
  that is just *unclassified* is named after the last classified name above
  it (*Unclassified Bacteroidetes*). When that name is used on more than one
  level, as when a phylum and a class are both *Actinobacteria*, the level is
  added (*Unclassified Actinobacteria (Class)*), so the sequences under each
  stay apart.

Unclassified sequences
^^^^^^^^^^^^^^^^^^^^^^

On the left of the window, *Unclassified* offers four choices
(``--unclassified`` on the command line). An unclassified feature is any
feature with *unclassified* in its name, in any case: a category named
*Unclassified*, and equally each ``unclassified p__Pseudomonadota`` or
``unclassified f__Azoamicaceae`` of a SingleM profile.

* **Use only for calculating feature proportions** (``proportions-only``),
  which STAMP starts with: every unclassified feature counts in the total
  of each sample, so proportions are taken among all sequences, and is then
  set aside: it is not a feature, is not tested, and is not counted among
  the tests a multiple test correction allows for. Samples often differ in
  how much of them is unclassified, and this keeps that in the
  proportions: a genus that is 2% of a sample is 2% whether a tenth or a
  half of the sample could be named.
* **Retain unclassified features** (``retain``): unclassified features are
  features like any other and are tested. (This is what STAMP 2 started
  with.)
* **Remove unclassified features** (``remove``): they are dropped
  altogether, and proportions are taken among the classified sequences
  only, so the named features of every sample add up to 100% however much
  of it was unclassified.
* **Pool into a single feature** (``pool``): the unclassified features are
  added together into one feature named *Unclassified*, which is tested
  like any other. With a *Parent level*, the unclassified features of each
  parent category are pooled separately, since each is a proportion of its
  own parent, and named for it: *Unclassified (Firmicutes)*.

The choice applies to **every analysis and plot**, so the same profiles
are compared everywhere: the tests of features, the correlations, and the
analyses of whole communities (PCoA, NMDS, db-RDA, CCA, PERMANOVA, ANOSIM, PERMDISP,
the Mantel test, the distances between samples, alpha diversity,
rarefaction, shared features and rank abundance). Two consequences of
*Use only for calculating feature proportions* for whole communities:

* **Distances between samples** (Bray-Curtis and Euclidean) compare the
  named features as proportions of the whole sample, so the proportions of
  a sample add up to less than 100% and two samples with the same named
  features in the same ratios, but different unclassified shares, are some
  distance apart. Jaccard, Sørensen and Aitchison distances do not depend on the
  unclassified share.
* **Alpha diversity and rarefaction** describe a whole sample, so here the
  unclassified sequences count as one more category, exactly as with *Pool
  into a single feature*.

Parent level
^^^^^^^^^^^^

Proportions are normally taken against the **entire sample**. Choosing a
*parent level* takes them against the parent category instead: with the
parent level set to *Phylum*, each genus is a proportion of its phylum.
This asks a different question: whether a genus makes up a larger share of
its phylum, rather than of the whole community.

Metadata
--------

The metadata file is also tab-separated. Its first column holds the sample
names, exactly as in the profile; each further column is a **field**.

.. code-block:: text

   Sample   Site    Treatment   Subject   pH
   S1       gut     control     A         6.8
   S2       gut     drug        A         6.5
   S3       skin    control     B         5.2

* A field with names (here *Site*, *Treatment*) defines groups: choose it as
  the *Group field* to compare its groups.
* A field of numbers (here *pH*) can be correlated with every feature in
  the :ref:`correlation analysis <correlation>`. Samples without a number
  are left out.
* A field naming the subject or site each sample came from (here *Subject*)
  pairs samples for the :ref:`paired tests <paired-tests>`.

Samples in the profile that are missing from the metadata, or the other
way round, are reported when the file is loaded, as is a field name used
for more than one column (the first of them is used). A column after the
first with no heading is an error naming the column.

Other formats
-------------

**File > Load profile file** also opens these formats directly, converting
them as they are read. STAMP tells every format apart by its contents, not
by the file extension; if a file's format cannot be determined from its
contents, STAMP asks which format it is. The dialog starts by showing the
files of every format (*All profile files*); its list of file types narrows
what is shown to one format, such as *STAMP profile (\*.spf, \*.spf.gz)* or
*BIOM table (\*.biom, \*.biom.gz)*, or widens it to *All files*. The choice
only changes which files are listed: a file opens the same way under any of
them.

.. list-table::
   :header-rows: 1
   :widths: 30 70

   * - Format
     - Notes
   * - BIOM (JSON or HDF5, ``.biom``)
     - From QIIME and similar tools. STAMP asks which observation metadata
       field holds the hierarchy (usually *taxonomy*); the observation ids
       are the lowest level. Names keep their rank prefixes
       (``p__Firmicutes``), and the hierarchy is made strict as it is read
       (see :ref:`lineage-gaps`).
   * - mothur
     - A taxonomy file with a groups file, and optionally a names file.
       STAMP asks for the other files after the first. The hierarchy is
       made strict as it is read (see :ref:`lineage-gaps`).
   * - SingleM condensed profile (usually ``.tsv``)
     - The output of ``singlem pipe -p`` or ``singlem summarise``: a
       tab-separated table whose first line names the columns ``sample``,
       ``coverage`` and ``taxonomy``, with any number of samples in one
       file. The variant written with
       ``--output-taxonomic-profile-with-extras`` is read too (its
       ``coverage`` column is used). See :ref:`singlem-profiles`.
   * - Sandpiper profile (``.json``)
     - The condensed profile of one run from the Sandpiper web service
       (``https://sandpiper.qut.edu.au/api/condensed/<run>``, GTDB or GlobDB
       taxonomy). Each file is one sample, named by its ``sample_name`` (or
       else the file name).
   * - mOTUs profile
     - ``motus profile`` (with or without ``-c``, ``-p``, ``-u``, ``-q``,
       ``-k`` or ``-A``) and ``motus merge`` tables of mOTUs 2 and 3, and the
       counts and ``.relab`` files of mOTUs 4. See :ref:`motus-profiles`.
   * - MetaPhlAn profile
     - ``metaphlan -t rel_ab`` or ``-t rel_ab_w_read_stats``,
       ``merge_metaphlan_tables.py`` and ``sgb_to_gtdb_profile.py`` output.
       See :ref:`metaphlan-profiles`.
   * - Kraken report
     - ``kraken2 --report`` (also with ``--report-minimizer-data``), Kraken 1
       reports, and MPA-style reports (``--use-mpa-style``, KrakenTools'
       ``kreport2mpa.py`` and ``combine_mpa.py``). See :ref:`kraken-reports`.
   * - Bracken output
     - The abundance table (``.bracken``), ``combine_bracken_outputs.py``
       tables, and the report Bracken writes in Kraken's layout (``-w``).
   * - HUMAnN tables
     - ``<sample>_genefamilies.tsv``, ``<sample>_pathabundance.tsv`` and
       ``<sample>_pathcoverage.tsv``, and the tables HUMAnN's tools make
       from them (joined, renormalised, regrouped, renamed, split). See
       :ref:`humann-tables`.
   * - PICRUSt2 tables
     - The functions predicted from 16S sequences
       (``EC_metagenome_out/pred_metagenome_unstrat.tsv.gz`` and the KO, COG,
       Pfam and TIGRFAM ones), MetaCyc pathway abundance and coverage
       (``pathways_out/path_abun_unstrat.tsv.gz``, ``path_cov_unstrat.tsv.gz``),
       the contributions of each sequence (``--stratified``, long or
       ``--wide_table``), and the same with ``add_descriptions.py``'s
       descriptions. See :ref:`picrust2-tables`.
   * - IMG/M function table
     - A table exported from IMG/M with the columns ``Func_id`` and
       ``Func_name`` and one column per genome or metagenome: COGs (to which
       the COG categories are added), Pfam, KO, EC or TIGRFAM. See
       :ref:`img-tables`.

Profilers usually write one file per sample. Choose the files of all
samples together in the file dialog (they must come from one tool), or load
their directory.

.. _supported-versions:

Supported versions
^^^^^^^^^^^^^^^^^^

The readers follow each tool's own source and documentation, as of
November 2026, and have been checked against real output of the versions
given in the example files' README (below).

.. list-table::
   :header-rows: 1
   :widths: 16 20 64

   * - Tool
     - Versions
     - Outputs read
   * - SingleM
     - 0.13 and later
     - ``pipe -p``; ``summarise --output-taxonomic-profile`` (and
       ``-with-extras``)
   * - Sandpiper
     - 1.0 and later
     - condensed profile (JSON)
   * - mOTUs
     - 2.x, 3.x, 4.x
     - ``profile`` (default, ``-c``, ``-p``, ``-u``, ``-q``, ``-k``, ``-A``;
       in 4.x the counts and ``.relab`` files); ``merge``
   * - MetaPhlAn
     - 3.x, 4.x (2.x without its header)
     - ``-t rel_ab``, ``-t rel_ab_w_read_stats``;
       ``merge_metaphlan_tables.py``; ``sgb_to_gtdb_profile.py``
   * - Kraken
     - 1.x, 2.x
     - ``--report`` (6 columns, or 8 with ``--report-minimizer-data``);
       ``--use-mpa-style``; KrakenTools ``kreport2mpa.py``, ``combine_mpa.py``
   * - Bracken
     - 2.x, 3.x
     - ``.bracken`` tables; ``combine_bracken_outputs.py``; ``-w`` reports
   * - HUMAnN
     - 3.x (and 2.x, whose tables are the same)
     - gene families, pathway abundance, pathway coverage; tables from
       ``humann_join_tables``, ``humann_renorm_table``,
       ``humann_regroup_table``, ``humann_rename_table``,
       ``humann_split_stratified_table``
   * - PICRUSt2
     - 2.x (checked with 2.6.4)
     - ``pred_metagenome_unstrat``, ``pred_metagenome_contrib``
       (``--stratified``), ``pred_metagenome_strat`` (``--wide_table``);
       ``path_abun_unstrat``, ``path_cov_unstrat`` (``--coverage``),
       ``path_abun_contrib``, ``path_abun_strat`` and
       ``path_abun_unstrat_per_seq`` (``--per_sequence_contrib``);
       ``add_descriptions.py`` output
   * - IMG/M
     - function profile export
     - COG tables (with the COG categories added), and tables of Pfam,
       KO, EC, TIGRFAM or other functions (see :ref:`img-tables`)

Not read: PICRUSt (version 1), whose tables are BIOM files (load them as
BIOM tables), KrakenUniq reports, KrakenTools ``combine_kreports.py`` tables,
CAMI-format output (mOTUs ``-C``, MetaPhlAn ``--CAMI_format_output``), the
Krona pages SingleM can write, and HUMAnN 4, which is still in alpha
(tables in its layout load as far as they follow HUMAnN 3's, but have not
been checked against real output).

.. _profile-directory:

Loading a directory of profiles
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

**File > Load profile directory** loads every profile directly in a
directory (not in its subdirectories) as one profile, one sample per file
or per column of a merged table, its samples in the order of the file
names. Other files in the directory, such as reads or logs, are skipped and
named in a message; only their first 64 KB are read to tell what they are.
A sample may be in only one file.

A directory may hold profiles of several kinds: HUMAnN writes three tables
for each sample, a Bracken run leaves Kraken's reports beside Bracken's,
and PICRUSt2 writes the functions and their contributions side by side. STAMP then asks which kind to load, offering the kind with the
most files first; the files of the other kinds are skipped. Files of two
kinds are never combined.

On the command line, ``--profile`` reads STAMP profiles, BIOM tables (JSON
or HDF5), profiler outputs and IMG/M tables—or a directory of profiler
outputs or IMG/M tables—directly in the same way; ``--profile-format``
chooses the kind to read from a directory that holds several (see
:ref:`cli-convert` for the names). mothur profiles need a separate groups
file alongside the taxonomy file, so on the command line convert them first
with ``stamp-cli convert mothur``.

The command line also converts files to STAMP profiles (see
:ref:`cli-convert`): the outputs of the profilers above, BIOM tables,
and mothur files.

.. _profiler-rules:

How profilers' outputs become profiles
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

The same rules apply to every profiler:

* A profile holds each row's **own** value; STAMP adds the rows up to get
  higher levels. Tools that list every rank with the value of the whole
  clade (MetaPhlAn, mOTUs with ``-A``, MPA-style Kraken reports) are turned
  into own values: a clade's own value is its value less those of the
  clades listed below it. Differences smaller than the rounding of the
  printed numbers are taken as zero, so rounding makes no rows.
* A value that stops at a rank above the lowest (reads Kraken assigned to a
  genus, abundance MetaPhlAn left at a genus) goes into a row padded with
  ``unclassified <prefix><taxon>``, as for SingleM (below).
* What a tool could not place at all (Kraken's ``unclassified`` reads and
  reads assigned to ``root``; MetaPhlAn's ``UNCLASSIFIED`` or ``UNKNOWN``;
  mOTUs' ``unassigned``) is the row ``unclassified Root``, at every level.
  The *Unclassified* choice decides whether it is tested.
* A rank missing from a lineage (NCBI genera without a family, say) is
  filled with ``<parent> (no <rank>)``, for example ``Bacillales (no
  family)``.
* Read counts are kept as whole numbers; relative abundances and coverages
  to six significant digits.
* A file that holds one sample and does not name it gives the sample the
  file's name, without its extensions and a tool's usual suffix
  (``gut1_bracken_species.kreport`` is sample ``gut1``,
  ``S3_profile.txt`` is ``S3``).

.. _lineage-gaps:

Empty ranks and reused names in BIOM and mothur files
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

A profile's hierarchy must be strict: each name has one parent, and a
named level cannot be under an unclassified one. Taxonomies in BIOM tables
and mothur files often are not. STAMP changes the names it needs to, rank
by rank, and leaves the rest as they are:

* A rank that names nothing (an empty name, a bare Greengenes prefix such
  as ``o__``, as QIIME 1 writes, or *unclassified*) above a named rank is
  named after the last named rank above it, ``<parent> (no <rank>)``:
  ``c__Gammaproteobacteria; o__; f__Enterobacteriaceae`` becomes
  ``c__Gammaproteobacteria; c__Gammaproteobacteria (no order);
  f__Enterobacteriaceae``. The rank is taken from the prefix (``k``,
  ``d``, ``p``, ``c``, ``o``, ``f``, ``g``, ``s``); without one it is the
  level's number, as in ``Gammaproteobacteria (no level 4)``. Otherwise
  one ``o__`` would be under several classes, or a family under an
  unclassified order, and the profile could not be loaded.
* Ranks that name nothing at the end of a lineage are left unclassified.
  In a mothur profile they are *unclassified*; in a BIOM table, where the
  observation id below must have a classified parent, they are
  ``unclassified <last name>`` (``unclassified p__Firmicutes``), or
  ``unclassified Root`` for an observation with no taxonomy. Either way
  the *Unclassified* choice decides whether they are tested.
* A name found under more than one parent at a rank, as SILVA's
  "uncultured" is, takes its parent's name (``uncultured
  (Lachnospiraceae)``). *unclassified* is left as it is.

.. _singlem-profiles:

SingleM and Sandpiper profiles
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

SingleM, and Sandpiper (which holds SingleM profiles of public
metagenomes), give each taxon of the GTDB taxonomy a **coverage**: an
estimate of how many times over its genomes were sequenced. A taxon's
coverage is its **own**, not including that of its descendants: coverage
given to a family is what SingleM could not place in any of its genera.
STAMP makes a profile with seven levels, *Domain*, *Phylum*, *Class*,
*Order*, *Family*, *Genus* and *Species*:

* Taxa are named without their GTDB rank prefixes (``Bacillota``, not
  ``p__Bacillota``).
* Coverage that stops at a higher rank goes into a row padded with
  ``unclassified <taxon>`` at every lower level, the taxon written with its
  rank prefix. Coverage of the family ``f__Oscillospiraceae`` becomes:

  .. code-block:: text

     Bacteria  Bacillota  Clostridia  Oscillospirales  Oscillospiraceae  unclassified f__Oscillospiraceae  unclassified f__Oscillospiraceae

  The prefix keeps these names distinct where GTDB uses one name at two
  ranks (``UBA644`` is both an order and a family). As the names contain
  *unclassified*, the *Unclassified* choice of the window (or
  ``--unclassified``) decides whether they are tested. Coverage that was
  not placed in any domain goes into ``unclassified Root`` rows.
* A name found under two different parents at the same rank (a genus in two
  families, which can happen when profiles come from different GTDB
  releases) is written as ``name (parent)``, so the hierarchy stays strict.
* Values are kept to six significant digits.

The values are coverages, not counts of sequences. Analyses that compare
proportions work with them, but those that need counts do not:
rarefaction and rarefying, and the count-based tests of two samples
(Fisher's exact test, the G-test and the chi-square test treat the values
as numbers of sequences). Prefer the group tests, which compare
proportions between samples.

.. _motus-profiles:

mOTUs profiles
^^^^^^^^^^^^^^

* Without ``-q``, mOTUs gives names at one rank only: a profile with one
  level, *mOTU* (``Kandleria vitulina [ref_mOTU_v31_00001]``) or the rank
  chosen with ``-k`` (*Genus*, ...).
* With ``-q`` (or ``-A``), and always in mOTUs 4, each mOTU has a lineage:
  levels *Kingdom* to *Species* (NCBI taxonomy, mOTUs 2 and 3) or *Domain*
  to *Species* (GTDB, mOTUs 4). The species keeps the mOTU's id
  (``Escherichia coli [ref_mOTU_v31_00095]``), so each mOTU stays a species
  of its own.
* Values are relative abundances, or with ``-c`` (and in mOTUs 4's counts
  file) counts of inserts. Profiles of counts and of relative abundances
  cannot be loaded together.
* Profiles with and without lineages cannot be loaded together.

.. _metaphlan-profiles:

MetaPhlAn profiles
^^^^^^^^^^^^^^^^^^

* Levels *Kingdom*, *Phylum*, *Class*, *Order*, *Family*, *Genus*,
  *Species* and, for MetaPhlAn 4, *SGB* (the species-level genome bin,
  ``t__SGB4951``). Names are kept as MetaPhlAn writes them
  (``Roseburia_intestinalis``). GTDB profiles from ``sgb_to_gtdb_profile.py``
  have levels *Domain* to *Species*.
* Values are relative abundances (percent, adding up to 100 with
  ``UNCLASSIFIED``), or with ``-t rel_ab_w_read_stats`` the estimated
  numbers of reads, which are used when they are there.
* A profile is named by its ``#SampleID`` line, unless that is MetaPhlAn's
  default (``Metaphlan_Analysis``), and then by its file name; a merged
  table by its column headings.

.. _kraken-reports:

Kraken and Bracken
^^^^^^^^^^^^^^^^^^

* A Kraken report gives each taxon its **direct** reads (the third
  column), which are the values. Levels are *Domain*, *Phylum*, *Class*,
  *Order*, *Family*, *Genus* and *Species*, and *Strain* when reads were
  assigned below a species (rank ``S1``; deeper ranks such as ``S2`` are
  counted with their ``S1``).
* Taxa without one of these ranks (``R1``, ``D1``, ``G1``, kingdoms) are
  not levels; their reads go to the ranked taxon above them. Taxa with no
  domain above them (viruses, in recent NCBI taxonomies) take the top
  unranked taxon below ``root``, such as ``Viruses``, as their domain.
* Bracken's ``.bracken`` table gives the reads it estimated for one rank
  only: a profile of one level, *Species* (or the rank Bracken was run at).
  Its ``-w`` report gives the same reads with their lineages; STAMP reads a
  Bracken report by its clade reads (a taxon's reads less those of the taxa
  listed below it), since Bracken 3.1 leaves the direct reads of a
  genus-level report at zero.
* Bracken leaves out unclassified reads; Kraken's reports have them.

.. _humann-tables:

HUMAnN tables
^^^^^^^^^^^^^

* **Gene families**: a family's strata (``|g__Bacteroides.s__Bacteroides_dorei``)
  add up to its community total, so a table with strata has the levels
  *Gene family*, *Genus* and *Species*; the ``unclassified`` stratum, and
  any part of the total in no stratum, is ``unclassified <family>`` at the
  lower levels. Without strata, the profile has the families only. Tables
  with strata and tables without them cannot be loaded together, since the
  families of the latter would all be unclassified at the genus and
  species.
* **Pathway abundance**: HUMAnN computes a pathway's community abundance on
  its own, and it is not the sum of the pathway's strata. The profile holds
  the community values, one level, *Pathway*. A table of strata alone (the
  ``_stratified.tsv`` of ``humann_split_stratified_table``) gives *Pathway*,
  *Genus* and *Species* instead, and cannot be loaded with tables of
  community values.
* **Pathway coverage**: coverage cannot be added up, so the profile holds
  the community coverage only; a table of strata alone is refused.
* ``UNMAPPED``, ``UNINTEGRATED`` and ``UNGROUPED`` are features like any
  other; leave them out with the feature selection if they should not be
  tested.
* Sample names are the column headings without ``_Abundance-RPKs``,
  ``_Abundance``, ``_Coverage`` and the like.
* Empty columns at the end of the lines (a tab at the end of the header or
  of every row, as some editors leave) are ignored. A row with more or
  fewer values than the header has samples is an error naming its line.

.. _picrust2-tables:

PICRUSt2 tables
^^^^^^^^^^^^^^^

PICRUSt2 predicts the functions of a community from its 16S sequences
(ASVs): each sequence's genome content is predicted from its place in a
tree of reference genomes, and weighted by the sequence's abundance.

* **Functions** (``pred_metagenome_unstrat.tsv.gz``): one level, named
  after the kind of function: *EC* (``1.1.1.1``), *KO* (``ko:K00001``),
  *COG*, *Pfam*, *TIGRFAM*, or *Function* for anything else. Tables of
  different kinds (EC numbers and KOs) cannot be loaded together.
* **Pathways**: one level, *Pathway* (``1CMET2-PWY``). Abundance and
  coverage (``path_cov_unstrat.tsv.gz``, made with ``--coverage``) have the
  same header; STAMP tells coverage by its values, which are fractions. As
  for HUMAnN, coverage is not something to add up.
* **Contributions** (``--stratified``): the long table PICRUSt2 writes by
  default (``pred_metagenome_contrib.tsv.gz``, ``path_abun_contrib.tsv.gz``,
  using its ``taxon_function_abun`` column) or the wide one of
  ``--wide_table`` (``pred_metagenome_strat.tsv.gz``,
  ``path_abun_strat.tsv.gz``). Two levels, the function and the
  *Sequence*. A sequence contributes to many functions, and a STAMP name has
  one parent, so each sequence is named within its function:
  ``20e568023c10eaac834f1c110aacea18 (2.1.1.190)``. In PICRUSt2 2.6 the
  contributions add up to the unstratified values, so the function level of
  a contribution table equals the unstratified table (for
  ``path_abun_strat.tsv.gz``, the table ``path_abun_unstrat_per_seq.tsv.gz``).
* **Descriptions** (``add_descriptions.py``): the feature is named
  ``<id>: <description>``, for example ``1.1.1.1: Alcohol dehydrogenase``.
* Values are predicted counts (abundances weighted by predicted copy
  numbers), not whole numbers, so they are kept to six significant digits.
* PICRUSt2's other tables are not profiles of functions and are skipped in
  a directory: ``seqtab_norm.tsv.gz`` (the sequence abundances divided by
  their 16S copy numbers, which can be loaded as a STAMP profile of the
  sequences), ``weighted_nsti.tsv.gz`` and ``path_abun_predictions.tsv.gz``.
* ``pathways_out`` made with ``--per_sequence_contrib`` holds two pathway
  abundance tables of the same samples; load the one you want as a file
  rather than the directory.

.. _img-tables:

IMG/M function tables
^^^^^^^^^^^^^^^^^^^^^

A function table exported from IMG/M (a "function profile" of genomes or
metagenomes) has the headings ``Func_id`` and ``Func_name``, then one column
of counts per genome or metagenome. STAMP recognises it by those headings
and loads it as it is, like a profiler's output: one file, several together
(each with its own samples), or a directory.

* **COGs**: when every identifier is a COG, the COG functional categories
  are added above the COGs, giving four levels: *COG classes* (such as
  *Metabolism*), *COG category names*, *COG category codes* and *COGs*. A
  COG is named by its identifier and annotation, ``COG0061: Predicted
  sugar kinase``, since many COGs share an annotation.
* A COG in **several categories** (106 of the 1,597 COGs of the MouseGut
  example, code ``EH`` say) is a category of its own: its category name is
  the names of its categories joined with "; ", and its class is theirs,
  or *Multiple classes* when they belong to different classes. ``stamp-cli
  convert cog --assign-to-each-code`` instead gives such a COG to each of
  its categories (see :ref:`cli-convert`).
* **Other functions** (Pfam, KO, EC, TIGRFAM): one level, *Functions*, each
  feature named ``<id>: <name>``, or ``<id>`` when it has no name (with the
  prefix ``ID`` if the identifier is a number, ``ID12345``, so that it is
  not taken for a count).
* A function listed more than once in a file has its counts added up.
* An identifier the COG tables do not know is an error, naming it.
* Blank lines, also before the header, are skipped, and empty columns at
  the end of the lines (a tab at the end of the header or of every row)
  are ignored. A row with more or fewer counts than the header has samples
  is an error naming the file and line, rather than a count put under
  another file's sample.

STAMP 2 could not load these tables, nor the profiles its *Append COG
categories* wrote from them, because COGs that share an annotation broke
the hierarchy.

Example data
------------

**File > Open example data** loads one of these data sets:

* **Enterotypes**: genus-level profiles of 39 human faecal metagenomes and
  their enterotypes (fractional estimated counts). Good for comparing groups.
* **Coal seam gas**: taxonomic profiles of 44 samples of coal cores, drill
  cuttings and produced water (An et al. 2013, *Environ. Sci. Technol.*
  47:10708), as counts of sequences with a full taxonomy. Good for the
  diversity, rarefaction and community plots, which need counts.
* **Glacier-fed streams**: SingleM profiles (GlobDB R232, each metagenome
  subsampled to 10 million read pairs) of 158 metagenomes of the sediment
  of glacier-fed streams in
  nine mountain ranges (Michoud et al. 2025, *Nature Microbiology* 10:217),
  Domain to Species, an upstream and a downstream reach of each stream,
  with the measurements made at each reach. Values are coverage, not
  counts. Good for the paired tests of two groups, comparing many groups
  of unequal size, correlations with measurements, the sample filter, the
  heatmap of groups, the map and co-occurrence; see
  :doc:`example_glacier_streams`. Whereas ordinary data open at the top
  level of the hierarchy grouped by the first metadata field, this example
  is pre-set to open in *Multiple groups* at the *Family* level grouped by
  ``Mountain_range``, on the *Ordination* plot. To compare the reaches, choose ``Reach`` as the group
  field and ``Glacier`` in *Samples paired by*.

More examples are in the ``examples`` directory of the source repository.
``tests/data/input_file_formats`` holds small example inputs in every format
STAMP reads (SingleM, Sandpiper, mOTUs, MetaPhlAn, Kraken 2, Bracken,
HUMAnN, BIOM, mothur and IMG/M COG), all of one made-up community of ten
gut metagenomes, five healthy and five with IBD, with a metadata file
(``metadata.tsv.gz``, field *Group*). They are illustrative: the numbers
were drawn at random by ``make_examples.py`` in that directory, in each
tool's exact format. Every file there is gzip-compressed, and STAMP reads
them as they are. Each tool's directory also holds real output of that tool in a
``stool_SRR17283923`` folder: one human stool metagenome (run SRR17283923,
subsampled to 1,000,000 read pairs), profiled with SingleM
0.21.4, mOTUs 3.1 and 4.1, MetaPhlAn 4.1.1, HUMAnN 3.9, Kraken 2.17.2 and
Bracken 3.1 (and Sandpiper's profile of the whole run). A single sample
cannot be analysed on its own; these files show what each tool writes.
``PICRUSt2/chemerin`` holds PICRUSt2 2.6.4's output for the 16S data of
PICRUSt2's tutorial: 24 mouse stool samples, chemerin knockout (``KO``) and
wild type (``WT``) mice from two facilities, with their metadata (fields
*Genotype* and *Facility*), so these can be analysed: for example the
pathways of the knockout against the wild-type mice.
