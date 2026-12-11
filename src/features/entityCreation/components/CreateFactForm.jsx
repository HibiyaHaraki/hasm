import { Form } from "react-bootstrap";
import ExperienceSelect from "./ExperienceSelect";
import FactTimeFields from "../../../components/FactTimeFields";
import SecurityLevelField from "./SecurityLevelField";

// [REQ-04-RULE-031][REQ-08-012][REQ-08-014][REQ-08-017][REQ-08-018][REQ-08-022] Dedicated FACT creation form:
// required name, calendar-only start/end dates, Belonging EXPERIENCE multi-select.
function CreateFactForm({ value, onChange, experiences }) {
  return (
    <>
      <Form.Group className="mb-2" controlId="fact-name">
        <Form.Label>Name</Form.Label>
        <Form.Control
          value={value.name}
          onChange={(event) => onChange({ ...value, name: event.target.value })}
          required
        />
      </Form.Group>
      <SecurityLevelField id="fact-security-level" value={value.securityLevel}
        onChange={(securityLevel) => onChange({ ...value, securityLevel })} />
      <FactTimeFields id="fact" start={value.startTime} end={value.endTime} mode={value.timeMode}
        onChange={(startTime, endTime, timeMode) => onChange({ ...value, startTime, endTime, timeMode })} />
      <ExperienceSelect controlId="fact-experience-id" label="Belonging EXPERIENCE"
        value={value.experienceIds} experiences={experiences}
        onChange={(experienceIds) => onChange({ ...value, experienceIds })} />
    </>
  );
}

export default CreateFactForm;
