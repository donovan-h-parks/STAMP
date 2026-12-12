# Cryosphere metagenomes

Taxonomic profiles of 531 public shotgun metagenomes from seven habitats of
the cryosphere. They come from 23 studies, each with its own NCBI or ENA
BioProject. The data set suits comparisons of many groups (the habitats or
the studies), ordinations of hundreds of samples, and maps.

| Habitat (*Ecosystem*) | Samples |
|---|---:|
| Glacier-fed stream (GFS) | 158 |
| Glacier forefield soil (GS) | 102 |
| Cryoconite (Cry) | 92 |
| Permafrost soil (PS) | 71 |
| Glacier ice (GI) | 46 |
| Polar desert soil (PDS) | 37 |
| Snow (Sn) | 25 |

The 158 glacier-fed stream samples are those of the
[GlacierFedStreams](../GlacierFedStreams/README.md) example, with the same
values and measurements.

## Files

### `cryosphere.spf.gz`

STAMP profile, gzip-compressed (STAMP reads it as it is): 531 metagenomes ×
11,678 rows, seven levels (Domain, Phylum, Class, Order, Family, Genus,
Species) in the GlobDB R232 taxonomy.

Each metagenome was subsampled at random to 10 million read pairs and
profiled with SingleM against GlobDB R232, as for the glacier-fed stream
example. Values are SingleM estimates of genome coverage; they are **not**
counts of reads. Coverage that SingleM could only place at a higher rank is
in `unclassified <rank>__<taxon>` rows.

### `cryosphere.metadata.tsv.gz`

One row per sample (first column, *Sample*), 83 fields. Empty cells are
values that were not recorded or do not apply (for example, the glacier and
stream measurements of samples that are not from a glacier-fed stream).

| Fields | Contents |
|---|---|
| *Dataset* | Glacier-fed streams (158) or Other cryosphere (373) |
| *Ecosystem*, *Ecosystem_with_abbr*, *Ecosystem_abbr* | The habitat (table above), with and without its abbreviation |
| *Layer* | Active layer or Permafrost for the permafrost samples that record it; otherwise Not applicable |
| *Study*, *Primary_paper*, *Primary_paper_DOI* | The study the sample comes from (table below) |
| *BioProject*, *BioSample*, *Run*, *Sample_title* | The public records of the sample |
| *Country*, *Locality*, *Latitude*, *Longitude*, *Abs_latitude*, *Hemisphere* | Where the sample was taken; *Hemisphere* is Northern, Southern or Tropics |
| *Collection_year* | 2006 to 2022 |
| *Instrument*, *Run_Gbp*, *Read_pairs_M*, *Mean_read_length* | The sequencing run |
| *Read_pairs_used_M* | Read pairs profiled, in millions (10 for every sample) |
| *Total_coverage* | Sum of the SingleM coverage of the sample (127 to 992) |
| *rplB_reads*, *rplB_OTUs*, *Coverage_ok*, *Marker_reads_ok* | Reads and OTUs of the *rplB* marker gene, and the checks on coverage and marker reads that every sample passed |
| *In_Ezzat_2025* | Whether the sample is among those of Ezzat et al. (2025); empty for the glacier-fed stream samples |
| *Mountain_range* (and the forms with abbreviations), *Reach*, *Glacier*, *Replicate*, *First_replicate*, *Glacier_name*, *Collection_date*, *In_Michoud_2025*, *Original_run*, *Original_label*, and the glacier, stream water and sediment measurements | The glacier-fed stream samples only; described in the [GlacierFedStreams](../GlacierFedStreams/README.md) example. Fields not in that example: *Sampling_time*, *Snout_latitude*, *Snout_longitude*, *Elevation_above_snout_m*, *GLIMS_ID*, *RGI_v6_ID*, *Glacier_max_elevation_m*, *Glacier_mean_elevation_m*, *Ablation_area_aspect*, *Dissolved_oxygen_saturation_pct*, the ions *NO2_ug_l*, *Na_mg_l*, *K_mg_l*, *Mg_mg_l*, *Ca_mg_l*, *Cl_mg_l*, and the sediment enzyme activities and bacterial production (*…_nmol_g_h*, *Bacterial_production_ngC_g_h*) |

## Studies and BioProjects

| Study | Samples | Habitats | Where | BioProject | Paper |
|---|---:|---|---|---|---|
| Michoud 2025 | 158 | Glacier-fed stream | Nine mountain ranges (see GlacierFedStreams) | [PRJNA781406](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA781406) | Michoud G et al. 2025. Mapping the metagenomic diversity of the multi-kingdom glacier-fed stream microbiome. *Nat Microbiol* 10:217–230. doi:[10.1038/s41564-024-01874-9](https://doi.org/10.1038/s41564-024-01874-9) |
| Liu 2022 | 80 | Glacier ice (38), snow (23), cryoconite (19) | China | [PRJNA813429](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA813429) | Liu Y et al. 2022. A genome and gene catalog of glacier microbiomes. *Nat Biotechnol* 40:1341–1348. doi:[10.1038/s41587-022-01367-2](https://doi.org/10.1038/s41587-022-01367-2) |
| Varliero 2021a | 56 | Glacier forefield soil (50), cryoconite (5), glacier ice (1) | Greenland, Svalbard, Sweden | [PRJEB41174](https://www.ebi.ac.uk/ena/browser/view/PRJEB41174) | Varliero G, Anesio AM, Barker GLA. 2021. A taxon-wise insight into rock weathering and nitrogen fixation functional profiles of proglacial systems. *Front Microbiol* 12:627437. doi:[10.3389/fmicb.2021.627437](https://doi.org/10.3389/fmicb.2021.627437) |
| Ricci 2025 | 41 | Glacier forefield soil | Switzerland, Antarctica | [PRJNA1178459](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA1178459) | Ricci F et al. 2025. Metabolically flexible microorganisms rapidly establish glacial foreland ecosystems. *Nat Commun*. doi:[10.1038/s41467-025-66734-4](https://doi.org/10.1038/s41467-025-66734-4) |
| Hauptmann 2017 | 31 | Cryoconite | Greenland | [PRJNA360211](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA360211) | Hauptmann AL et al. 2017. Contamination of the Arctic reflected in microbial metagenomes from the Greenland ice sheet. *Environ Res Lett* 12:074019. doi:[10.1088/1748-9326/aa7445](https://doi.org/10.1088/1748-9326/aa7445) |
| Dragone 2022 | 22 | Polar desert soil | Antarctica | [PRJNA699250](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA699250) | Dragone NB et al. 2022. Elevational constraints on the composition and genomic attributes of microbial communities in Antarctic soils. *mSystems* 7:e01330-21. doi:[10.1128/msystems.01330-21](https://doi.org/10.1128/msystems.01330-21) |
| Murakami 2022 | 19 | Cryoconite | Asia, the Arctic, the Americas, Antarctica | [PRJDB11497](https://ddbj.nig.ac.jp/resource/bioproject/PRJDB11497) | Murakami T et al. 2022. Metagenomics reveals global-scale contrasts in nitrogen cycling and cyanobacterial light-harvesting mechanisms in glacier cryoconite. *Microbiome* 10:50. doi:[10.1186/s40168-022-01238-7](https://doi.org/10.1186/s40168-022-01238-7) |
| Woodcroft 2018 | 16 | Permafrost soil | Sweden | [PRJNA386568](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA386568) | Woodcroft BJ et al. 2018. Genome-centric view of carbon processing in thawing permafrost. *Nature* 560:49–54. doi:[10.1038/s41586-018-0338-1](https://doi.org/10.1038/s41586-018-0338-1) |
| Ortiz 2021 | 15 | Polar desert soil | Antarctica | [PRJNA630822](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA630822) | Ortiz M et al. 2021. Multiple energy sources and metabolic strategies sustain microbial diversity in Antarctic desert soils. *Proc Natl Acad Sci USA* 118:e2025322118. doi:[10.1073/pnas.2025322118](https://doi.org/10.1073/pnas.2025322118) |
| Hay 2023 | 14 | Glacier forefield soil (8), cryoconite (6) | Svalbard | [PRJEB59067](https://www.ebi.ac.uk/ena/browser/view/PRJEB59067) | Hay MC et al. 2023. Metagenome-assembled genomes from High Arctic glaciers highlight the vulnerability of glacier-associated microbiota and their activities to habitat loss. *Microb Genom* 9:001131. doi:[10.1099/mgen.0.001131](https://doi.org/10.1099/mgen.0.001131) |
| Liang 2021 | 14 | Permafrost soil | Russia | [PRJNA680161](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA680161) | Liang R et al. 2021. Genomic reconstruction of fossil and living microorganisms in ancient Siberian permafrost. *Microbiome* 9:110. doi:[10.1186/s40168-021-01057-2](https://doi.org/10.1186/s40168-021-01057-2) |
| Perez-Mon 2021 | 11 | Permafrost soil | Switzerland | [PRJNA647119](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA647119) | Perez-Mon C et al. 2021. Shotgun metagenomics reveals distinct functional diversity and metabolic capabilities between 12 000-year-old permafrost and active layers on Muot da Barba Peider (Swiss Alps). *Microb Genom* 7:000558. doi:[10.1099/mgen.0.000558](https://doi.org/10.1099/mgen.0.000558) |
| Rigou 2022 | 10 | Permafrost soil | Russia | [PRJEB47746](https://www.ebi.ac.uk/ena/browser/view/PRJEB47746) | Rigou S et al. 2022. Metagenomic survey of the microbiome of ancient Siberian permafrost and modern Kamchatkan cryosols. *microLife* 3:uqac003. doi:[10.1093/femsml/uqac003](https://doi.org/10.1093/femsml/uqac003) |
| Perini 2024 | 8 | Glacier ice (5), snow (2), cryoconite (1) | Greenland | [PRJNA1011216](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA1011216) | Perini L et al. 2024. Giant viral signatures on the Greenland ice sheet. *Microbiome* 12:91. doi:[10.1186/s40168-024-01796-y](https://doi.org/10.1186/s40168-024-01796-y) |
| Franzetti 2016 | 7 | Cryoconite | Italy, Pakistan | [PRJEB12327](https://www.ebi.ac.uk/ena/browser/view/PRJEB12327) | Franzetti A et al. 2016. Light-dependent microbial metabolisms drive carbon fluxes on glacier surfaces. *ISME J* 10:2984–2988. doi:[10.1038/ismej.2016.72](https://doi.org/10.1038/ismej.2016.72) |
| Wu 2023 | 7 | Permafrost soil | Not recorded | [PRJNA601698](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA601698) | Wu X et al. 2023. Microbial life in 25-m-deep boreholes in ancient permafrost illuminated by metagenomics. *Environ Microbiome* 18:33. doi:[10.1186/s40793-023-00487-9](https://doi.org/10.1186/s40793-023-00487-9) |
| Johnston 2016 | 5 | Permafrost soil | USA (Alaska) | [PRJEB10725](https://www.ebi.ac.uk/ena/browser/view/PRJEB10725) | Johnston ER et al. 2016. Metagenomics reveals pervasive bacterial populations and reduced community diversity across the Alaska tundra ecosystem. *Front Microbiol* 7:579. doi:[10.3389/fmicb.2016.00579](https://doi.org/10.3389/fmicb.2016.00579) |
| Jaarsma 2023 | 4 | Cryoconite | Greenland | [PRJNA942590](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA942590) | Jaarsma AH et al. 2023. Exploring microbial diversity in Greenland Ice Sheet supraglacial habitats through culturing-dependent and -independent approaches. *FEMS Microbiol Ecol* 99:fiad119. doi:[10.1093/femsec/fiad119](https://doi.org/10.1093/femsec/fiad119) |
| Xue 2020 | 4 | Permafrost soil | Svalbard | [PRJEB30872](https://www.ebi.ac.uk/ena/browser/view/PRJEB30872) | Xue Y et al. 2020. Metagenome-assembled genome distribution and key functionality highlight importance of aerobic metabolism in Svalbard permafrost. *FEMS Microbiol Ecol* 96:fiaa057. doi:[10.1093/femsec/fiaa057](https://doi.org/10.1093/femsec/fiaa057) |
| Liang 2019 | 3 | Permafrost soil | Russia | [PRJNA505516](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA505516) | Liang R et al. 2019. Predominance of anaerobic, spore-forming bacteria in metabolically active microbial communities from ancient Siberian permafrost. *Appl Environ Microbiol* 85:e00560-19. doi:[10.1128/AEM.00560-19](https://doi.org/10.1128/AEM.00560-19) |
| Venkatachalam 2024 | 3 | Glacier forefield soil | Svalbard | [PRJNA944391](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA944391) | Venkatachalam S et al. 2024. Ecological significance of *Candidatus* ARS69 and Gemmatimonadota in the Arctic glacier foreland ecosystems. *Appl Microbiol Biotechnol* 108:128. doi:[10.1007/s00253-023-12991-6](https://doi.org/10.1007/s00253-023-12991-6) |
| O'Connor 2026 | 2 | Glacier ice | Not recorded | [PRJNA1335554](https://www.ncbi.nlm.nih.gov/bioproject/PRJNA1335554) | O'Connor BRW et al. 2026. Bipolar investigation of near-surface glacial ice reveals an active microbial ecosystem driven by photosynthesis… (title shortened in the sample records). *ISME Commun*. doi:[10.1093/ismeco/ycag105](https://doi.org/10.1093/ismeco/ycag105) |
| Varliero 2021b | 1 | Permafrost soil | Greenland | [PRJEB42267](https://www.ebi.ac.uk/ena/browser/view/PRJEB42267) | Varliero G et al. 2021. Microbial characterisation and Cold-Adapted Predicted Protein (CAPP) database construction from the active layer of Greenland's permafrost. *FEMS Microbiol Ecol* 97:fiab127. doi:[10.1093/femsec/fiab127](https://doi.org/10.1093/femsec/fiab127) |

The glacier-fed stream samples are also described in:

> Ezzat L, Peter H, Bourquin M, et al. (2025). Global diversity and
> biogeography of the glacier-fed stream microbiome. *Nature*.
> doi:[10.1038/s41586-024-08313-z](https://doi.org/10.1038/s41586-024-08313-z)

## Things to keep in mind

- Coverage is not counts. Proportions, and the tests and plots of groups of
  samples, are fine; rarefaction, Chao1 and the count-based tests of two
  samples are not meaningful.
- Habitat and study are confounded: most studies sampled one habitat in one
  region, so a difference between habitats may also be a difference between
  laboratories, sequencing runs and years.
- Six samples have no coordinates and two have no collection year.

## Citing

Please cite the studies above for the samples you use, SingleM (Woodcroft
et al. 2025, *Nature Biotechnology*) for the profiles, and GlobDB (Speth et
al. 2025, *Bioinformatics Advances*,
doi:[10.1093/bioadv/vbaf280](https://doi.org/10.1093/bioadv/vbaf280)) for
the reference genomes and taxonomy.
