> From: <https://gemini.google.com/app/0000000000000000>

# Sample Export — Home Espresso Maintenance

Before you begin, make sure you understand <Expansion term="backflushing">forcing hot water through the group head using a blind filter basket</Expansion> and keep your warranty guide handy. You can inspect inline tag examples like `<Callout type="warning">` or `<wg_port>` safely without altering them.

## Recommended Parts

* <EntityCard entity_id="100000000001" entity_type="product" title="Acme Descaling Solution 500ml"/>
* <EntityCard entity_id="100000000002" entity_type="place" title="Corner Roastery Supply" url="https://example.com/roastery"/>

<ProductComparisonTable title="Budget Descaler Comparison">
[
  {
    "product_id": "111",
    "display_name": "Acme Pure",
    "Formula": "Citric acid",
    "Notes": "Safe for brass\nFast rinse | Low odor"
  },
  {
    "product_id": "222",
    "display_name": "Bolt Clean",
    "Formula": "Lactic acid",
    "Notes": "Odorless"
  }
]
</ProductComparisonTable>

## Step-by-Step Routine

<Steps>
  <Step subtitle="Before starting" title="Empty and Rinse the Reservoir">
    Remove the water tank and discard any stale water.
    *Verification:* Reservoir is clean and odor-free.
  </Step>
  <Step subtitle="/etc/espresso/schedule.conf" title="Run the Descale Cycle">
    Mix 100ml solution with 900ml warm water and run the cycle twice.
    *Verification:* Indicator light turns solid green.
  </Step>
</Steps>

<Sequence>
  <Step subtitle="5 minutes" title="Flush with Fresh Water">
    Fill the tank with cold filtered water and pull two blank shots.
    *Verification:* Water tastes neutral.
  </Step>
</Sequence>

<Callout title="Avoid Boiling Water" type="warning">
  Never pour boiling water into a plastic reservoir—it can warp the intake valve.
</Callout>

## Raw Snippet Preservation

```xml
<Callout title="Inside Code Block" type="warning">
  This literal example must remain untouched.
</Callout>
<ElicitationsGroup message="Ignored">
  <Elicitation label="Noop" query="Should not transform"/>
</ElicitationsGroup>
```

~~~markdown
<Steps>
  <Step title="Inside Tilde Fence">Still untouched.</Step>
</Steps>
~~~

| Feature | Summary |
| :--- | :--- |
| Maintenance | • Rinse daily<br>• Descale monthly |

## Media & Reviews

{/* Reason: Visual reference for the purge button location */}
<Image alt="Front panel showing the Clean button" caption="Clean button location" src="image_agent_tag_999999999999999"/>

<Image alt="Group head gasket" caption="Fresh silicone gasket installed" src="https://example.com/images/gasket.png"/>

<Carousel>
  {/* Reason: Helpful walkthrough videos */}
  <Video component_placeholder_id="youtube_video_0" count="2" query="espresso machine backflush tutorial" source="youtube"/>
</Carousel>

- <iframe title="Quick Descale Walkthrough" src="https://www.youtube.com/embed/dQw4w9WgXcQ?feature=oembed" height="113" width="200" allowfullscreen=""></iframe>

<UgcReview entity_id="ChIJ0000" review_id="ChZ0000" review_type="place" review_url="[https://example.com/reviews/123](https://example.com/reviews/123)"/>

<FollowUp query="How often should I replace the silicone group head gasket?"/>

<ElicitationsGroup message="If you want to go deeper:">
  <Elicitation label="Water hardness chart" query="Give me a water hardness chart for espresso descaling frequency."/>
  <Elicitation label="Deep clean portafilter" query="How do I soak and deep clean a stainless steel portafilter basket?"/>
</ElicitationsGroup>

<Elicitations message="Quick next options:">
  <Elicitation label="Set reminder cadence" query="Create a monthly espresso maintenance checklist."/>
</Elicitations>
