Functional annotation of lean and obese mouse gut communities was obtained from IMG/M:
http://img.jgi.doe.gov/cgi-bin/m/main.cgi

MouseGut.COG.profile.tsv is a COG function table as IMG/M exports it (Func_id,
Func_name, then one column per metagenome). STAMP v3 recognises it and loads it
directly (File > Load profile, or --profile on the command line), adding the COG
classes and categories above the COGs. The metadata file was created by hand.

STAMP v2 could not load this table: many COGs share an annotation, so its rows do
not form a strict hierarchy. To give multi-category COGs to each of their
categories instead of treating them as categories of their own, use:
  stamp-cli convert cog MouseGut.COG.profile.tsv --assign-to-each-code -o MouseGut.spf
